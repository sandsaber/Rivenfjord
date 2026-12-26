//! Read the compact interchange written by `graph_to_json`.

use serde::Deserialize;
use serde_json::{Map, Value};
use std::sync::Arc;

use super::expression_node::ExpressionNode;
use super::runtime::{
    expression_inputs_from_spec, node_kind_from_spec_full, optional_graph_port, Graph, NodeKind,
};

/// Read a compact graph. Node references are indices into the node array.
pub fn parse_graph_json(text: &str) -> Result<Graph, String> {
    let mut root = serde_json::from_str::<Map<String, Value>>(text)
        .or_else(|error| match repair_legacy_json(text) {
            Some(repaired) => serde_json::from_str(&repaired).map_err(|_| error),
            None => Err(error),
        })
        .map_err(|error| format!("invalid graph JSON: {error}"))?;
    let Some(Value::Array(nodes)) = root.remove("nodes") else {
        return Err("expected a JSON object with a nodes array".to_owned());
    };
    if nodes.is_empty() {
        return Err("nodes array is empty".to_owned());
    }

    let mut graph = Graph::new();
    for (index, node) in nodes.into_iter().enumerate() {
        if !node.is_object() {
            return Err(format!("node {index} must be an object"));
        }
        let spec = serde_json::from_value::<CompactNode>(node)
            .map_err(|error| format!("node {index}: {error}"))?;
        let kind = spec
            .into_kind()
            .map_err(|error| format!("node {index}: {error}"))?;
        graph.push(kind);
    }
    Ok(graph)
}

#[derive(Deserialize)]
struct CompactNode {
    kind: String,
    #[serde(default = "unconnected")]
    a: i64,
    #[serde(default = "unconnected")]
    b: i64,
    #[serde(default = "unconnected")]
    c: i64,
    #[serde(default = "unconnected")]
    d: i64,
    value: Option<CompactFloat>,
    value2: Option<CompactFloat>,
    #[serde(default)]
    ints: Vec<i64>,
    #[serde(default)]
    floats: Vec<CompactFloat>,
    #[serde(default)]
    expr: String,
    vars: Option<Vec<String>>,
    ports: Option<Vec<i64>>,
}

fn unconnected() -> i64 {
    -1
}

impl CompactNode {
    fn into_kind(self) -> Result<NodeKind, String> {
        if self.kind == "Expression" {
            if let (Some(names), Some(ports)) = (&self.vars, &self.ports) {
                if !names.is_empty() {
                    return expression_inputs_from_spec(&self.expr, names, ports);
                }
            }
            let parsed = ExpressionNode::new(&self.expr, &[("x", 0), ("y", 1), ("z", 2)])?;
            return Ok(NodeKind::Expression {
                x: optional_graph_port(self.a),
                y: optional_graph_port(self.b),
                z: optional_graph_port(self.c),
                expr: Arc::new(parsed),
            });
        }

        let value = self
            .value
            .map(CompactFloat::value)
            .transpose()?
            .unwrap_or(0.0);
        let value2 = self
            .value2
            .map(CompactFloat::value)
            .transpose()?
            .unwrap_or(0.0);
        let floats = self
            .floats
            .into_iter()
            .map(CompactFloat::value)
            .collect::<Result<Vec<_>, _>>()?;
        node_kind_from_spec_full(
            &self.kind, self.a, self.b, self.c, self.d, value, value2, &self.ints, &floats,
        )
        .ok_or_else(|| format!("unknown or invalid node kind '{}'", self.kind))
    }
}

/// JSON has no literals for these three floats. Only the exact strings
/// emitted by our writer are accepted in their place.
#[derive(Deserialize)]
#[serde(untagged)]
enum CompactFloat {
    Finite(f32),
    Special(SpecialFloat),
}

#[derive(Deserialize)]
enum SpecialFloat {
    #[serde(rename = "NaN")]
    Nan,
    #[serde(rename = "inf")]
    PositiveInfinity,
    #[serde(rename = "-inf")]
    NegativeInfinity,
}

impl CompactFloat {
    fn value(self) -> Result<f32, String> {
        match self {
            Self::Finite(value) if value.is_finite() => Ok(value),
            Self::Finite(_) => Err("number is outside the f32 range".to_owned()),
            Self::Special(SpecialFloat::Nan) => Ok(f32::NAN),
            Self::Special(SpecialFloat::PositiveInfinity) => Ok(f32::INFINITY),
            Self::Special(SpecialFloat::NegativeInfinity) => Ok(f32::NEG_INFINITY),
        }
    }
}

/// Old exports could write bare non-finite floats or a literal tab in an
/// expression. Try repairing those two cases only in the old writer's compact
/// layout, after strict JSON parsing has already failed.
fn repair_legacy_json(text: &str) -> Option<String> {
    if !text.starts_with(r#"{"nodes":[{"id":"#) || !text.ends_with("]}") {
        return None;
    }
    let mut output = String::with_capacity(text.len());
    let mut rest = text;
    let mut in_string = false;
    let mut escaped = false;
    while let Some(ch) = rest.chars().next() {
        if !in_string && output.ends_with([':', '[', ',']) {
            let special = ["NaN", "inf", "-inf"].into_iter().find_map(|token| {
                let tail = rest.strip_prefix(token)?;
                tail.starts_with([',', '}', ']']).then_some((token, tail))
            });
            if let Some((token, tail)) = special {
                output.push('"');
                output.push_str(token);
                output.push('"');
                rest = tail;
                continue;
            }
        }
        rest = &rest[ch.len_utf8()..];
        match ch {
            '\t' if in_string && !escaped => output.push_str("\\t"),
            '"' if !escaped => {
                in_string = !in_string;
                output.push(ch);
            }
            _ => output.push(ch),
        }
        escaped = in_string && ch == '\\' && !escaped;
    }
    (output != text).then_some(output)
}

#[cfg(test)]
mod tests {
    use super::parse_graph_json;
    use crate::generators::graph::function::{GraphFunction, NoFunctions};
    use crate::generators::graph::{
        graph_to_json, lower_everything, GraphInputs, GraphOutput, GraphPort, NodeKind,
    };
    use crate::generators::spot_noise::SpotNoise;

    /// The text a graph has once it went through the main function of a
    /// generator, as `get_graph_json` writes it after `set_graph_json` read it.
    fn through_main_function(text: &str) -> String {
        let graph = parse_graph_json(text).expect("the interchange reads");
        let function = GraphFunction::from_legacy_graph(&graph).expect("the graph converts");
        graph_to_json(&lower_everything(&function, &NoFunctions).expect("the graph lowers"))
    }

    fn sample(graph: &crate::generators::graph::Graph, x: f32, y: f32, z: f32) -> f32 {
        let compiled = crate::generators::graph::CompiledGraph::compile(graph).unwrap();
        let mut scratch = crate::generators::graph::CompiledScratch::new();
        let inputs = GraphInputs {
            x: &[x],
            y,
            z: &[z],
        };
        let mut outputs = Vec::new();
        compiled.generate_slice(&inputs, 1, &mut scratch, &mut outputs, false);
        let (_, values) = outputs
            .iter()
            .find(|(kind, _)| *kind == GraphOutput::Sdf)
            .unwrap();
        values[0]
    }

    /// Whether two interchange texts hold graphs that make the same thing.
    /// The main function writes its nodes in the order they feed the outputs,
    /// which is not the order they were written in.
    fn same_values(first: &str, second: &str) -> bool {
        let first = parse_graph_json(first).expect("the first reads");
        let second = parse_graph_json(second).expect("the second reads");
        if first.nodes().len() != second.nodes().len() {
            return false;
        }
        [
            (0.0f32, 0.0f32, 0.0f32),
            (1.0, 2.0, 3.0),
            (-4.0, 0.5, 2.0),
            (10.0, -10.0, 7.0),
            (0.75, 9.0, 9.0),
        ]
        .iter()
        .all(|&(x, y, z)| (sample(&first, x, y, z) - sample(&second, x, y, z)).abs() < 1e-5)
    }

    #[test]
    fn graph_json_decodes_escaped_strings_and_round_trips_tabs() {
        let text = r#"{"note":"\"]}", "nodes":[
            {"kind":"InputX"},
            {"comment":"text containing a \"quote\" and a } brace",
             "kind":"Expression","a":0,"expr":"\u0078\t+ 1"},
            {"kind":"OutputSdf","a":1}
        ]}"#;
        let graph = parse_graph_json(text).unwrap();
        assert_eq!(sample(&graph, 2.0, 0.0, 0.0), 3.0);
        let encoded = graph_to_json(&graph);
        assert!(encoded.contains(r#""expr":"x\t+ 1""#));
        assert!(same_values(text, &encoded));

        let legacy = encoded.replace(r#"\t"#, "\t");
        assert!(serde_json::from_str::<serde_json::Value>(&legacy).is_err());
        assert!(same_values(text, &legacy));

        let error = parse_graph_json(r#"{"nodes":[{"kind":"Expression","expr":"x + \"}\""}]}"#)
            .unwrap_err();
        assert!(error.contains("expression parse error"), "{error}");
    }

    #[test]
    fn graph_json_round_trips_nonfinite_values_from_both_writer_formats() {
        let legacy = r#"{"nodes":[{"id":0,"kind":"Constant","value":NaN},{"id":1,"kind":"Constant","value":-inf},{"id":2,"kind":"Constant","value":inf}]}"#;
        let graph = parse_graph_json(legacy).unwrap();
        let encoded = graph_to_json(&graph);
        assert!(serde_json::from_str::<serde_json::Value>(&encoded).is_ok());
        let read_back = parse_graph_json(&encoded).unwrap();
        assert!(matches!(read_back.nodes()[0].kind, NodeKind::Constant(value) if value.is_nan()));
        assert!(
            matches!(read_back.nodes()[1].kind, NodeKind::Constant(value) if value == f32::NEG_INFINITY)
        );
        assert!(
            matches!(read_back.nodes()[2].kind, NodeKind::Constant(value) if value == f32::INFINITY)
        );
    }

    #[test]
    fn graph_json_rejects_malformed_documents_and_values() {
        for malformed in [
            r#"{"nodes":[{"kind":"Constant"}]} trailing"#,
            r#"{"other":[{"kind":"Constant"}]}"#,
            r#"{"nodes":[{"kind":"Constant"}"#,
            r#"{"nodes":[["Constant"]]}"#,
            r#"{"nodes":[{"kind":"Constant","value":"1.0"}]}"#,
            r#"{"nodes":[{"kind":"Constant","value":1e100}]}"#,
            r#"{"nodes":[{"kind":"Constant","value":NaN}]}"#,
            r#"{"nodes":[{"kind":"Add","a":2.5}]}"#,
        ] {
            assert!(parse_graph_json(malformed).is_err(), "{malformed}");
        }
    }

    #[test]
    fn graph_json_round_trips_through_the_main_function() {
        let text = r#"{"nodes":[
            {"id":0,"kind":"InputX"},
            {"id":1,"kind":"InputY"},
            {"id":2,"kind":"InputZ"},
            {"id":3,"kind":"Constant","value":2.5},
            {"id":4,"kind":"Add","a":0,"b":3},
            {"id":5,"kind":"Expression","a":4,"b":1,"c":2,"expr":"x + y * z"},
            {"id":6,"kind":"SdfSphere","a":5,"b":1,"c":2},
            {"id":7,"kind":"ImageRepeat","a":0,"b":1,"value":0.75,"value2":1},
            {"id":8,"kind":"Min","a":6,"b":7},
            {"id":9,"kind":"OutputSdf","a":8}
        ]}"#;
        let again = through_main_function(text);
        assert!(same_values(text, &again), "{again}");
        // A second pass changes nothing more.
        assert_eq!(through_main_function(&again), again);

        // The brush a tool uses: a unit sphere unioned with the SDF it reads.
        let brush = r#"{"nodes":[{"id":0,"kind":"InputSdf"},{"id":1,"kind":"InputX"},{"id":2,"kind":"InputY"},{"id":3,"kind":"InputZ"},{"id":4,"kind":"Constant","value":1},{"id":5,"kind":"SdfSphere","a":1,"b":2,"c":3,"d":4},{"id":6,"kind":"Min","a":0,"b":5},{"id":7,"kind":"OutputSdf","a":6}]}"#;
        assert!(same_values(brush, &through_main_function(brush)));

        // The first model's defaults hold: a sphere with no wire to its radius
        // has radius 1, and nothing auto-connects.
        let unit = r#"{"nodes":[{"id":0,"kind":"InputX"},{"id":1,"kind":"InputY"},{"id":2,"kind":"InputZ"},{"id":3,"kind":"SdfSphere","a":0,"b":1,"c":2},{"id":4,"kind":"OutputSdf","a":3}]}"#;
        let graph = parse_graph_json(unit).unwrap();
        let lowered = lower_everything(
            &GraphFunction::from_legacy_graph(&graph).unwrap(),
            &NoFunctions,
        )
        .unwrap();
        assert!((sample(&lowered, 0.0, 0.0, 0.0) + 1.0).abs() < 1e-5);
        // An output nothing feeds gives zero, not y: the first model has no auto-connect.
        let loose = r#"{"nodes":[{"kind":"OutputSdf"}]}"#;
        let graph = parse_graph_json(loose).unwrap();
        let lowered = lower_everything(
            &GraphFunction::from_legacy_graph(&graph).unwrap(),
            &NoFunctions,
        )
        .unwrap();
        assert_eq!(sample(&lowered, 3.0, 5.0, 7.0), 0.0);
    }

    #[test]
    fn graph_json_reads_two_values_and_named_expression_inputs() {
        // A smoothstep keeps both edges, an image its fill and filter, an
        // expression the inputs its names bind to.
        let text = r#"{"nodes":[{"id":0,"kind":"InputX"},{"id":1,"kind":"Constant","value":4},{"id":2,"kind":"Smoothstep","a":0,"value":1.5,"value2":4.25},{"id":3,"kind":"Powi","a":2,"value":3},{"id":4,"kind":"Expression","a":1,"b":3,"c":-1,"d":-1,"expr":"u + v","vars":["u","v"],"ports":[1,3]},{"id":5,"kind":"OutputSdf","a":4}]}"#;
        let graph = parse_graph_json(text).expect("the interchange reads");
        assert!(matches!(
            graph.nodes()[2].kind,
            NodeKind::Smoothstep { edge0, edge1, .. } if edge0 == 1.5 && edge1 == 4.25
        ));
        assert!(matches!(
            &graph.nodes()[4].kind,
            NodeKind::ExpressionInputs { inputs, .. }
                if inputs.len() == 2 && inputs[0] == Some(GraphPort::new(1))
        ));
        let again = through_main_function(text);
        assert!(same_values(text, &again), "{again}");
        assert!(
            again.contains("\"ports\":[0,3],\"vars\":[\"u\",\"v\"]"),
            "{again}"
        );
        // The seed of a spots node travels as `ints`, its cell size as
        // `value` and its jitter as `value2`.
        let spots = r#"{"nodes":[{"id":0,"kind":"InputX"},{"id":1,"kind":"InputZ"},{"id":2,"kind":"Spots2D","a":0,"b":1,"value":16,"value2":0.5,"ints":[7]},{"id":3,"kind":"OutputSdf","a":2}]}"#;
        let graph = parse_graph_json(spots).expect("the interchange reads");
        assert!(matches!(
            &graph.nodes()[2].kind,
            NodeKind::Spot2D { spot, .. }
                if *spot == SpotNoise::new(7, 16.0, 0.5).unwrap()
        ));
        let again = through_main_function(spots);
        assert!(same_values(spots, &again), "{again}");
        assert!(again.contains("\"ints\":[7]"), "{again}");
        // A refused cell size is an error, and so is an unknown kind.
        assert!(parse_graph_json(r#"{"nodes":[{"kind":"Spots3D","value":-2}]}"#).is_err());
        assert!(parse_graph_json(r#"{"nodes":[{"kind":"Nope"}]}"#).is_err());
        assert_eq!(through_main_function(&again), again);
        // A name that is no identifier, or more names than ports, is refused.
        assert!(parse_graph_json(
            r#"{"nodes":[{"kind":"Expression","expr":"u","vars":["2u"],"ports":[0]}]}"#
        )
        .is_err());
        assert!(parse_graph_json(
            r#"{"nodes":[{"kind":"Expression","expr":"u + v","vars":["u","v"],"ports":[0]}]}"#
        )
        .is_err());
        assert!(parse_graph_json(r#"{"nodes":[{"kind":"Nope"}]}"#).is_err());
    }

    #[test]
    fn gradient_nodes_round_trip_with_their_warp() {
        use crate::generators::graph::runtime::WarpAxis;
        use crate::generators::noise::WarpConfig;
        let gradient = r#"{"nodes":[{"id":0,"kind":"InputX"},{"id":1,"kind":"InputZ"},{"id":2,"kind":"NoiseGradient2D","a":0,"b":1,"ints":[1,1,7,2,3,0],"floats":[0.05,30,2.5,0.4]},{"id":3,"kind":"OutputSdf","a":2}]}"#;
        let graph = parse_graph_json(gradient).expect("the interchange reads");
        let Some(NodeKind::NoiseGradient2D { axis, warp, .. }) =
            graph.nodes().iter().find_map(|node| match &node.kind {
                kind @ NodeKind::NoiseGradient2D { .. } => Some(kind),
                _ => None,
            })
        else {
            panic!("no gradient node: {:?}", graph.nodes());
        };
        // The axis, and every setting of the warp.
        assert_eq!(*axis, WarpAxis::Y);
        assert_eq!(
            **warp,
            WarpConfig {
                noise_type: Some(crate::fastnoise_lite::DomainWarpType::OpenSimplex2Reduced),
                seed: Some(7),
                frequency: Some(0.05),
                amplitude: Some(30.0),
                fractal_type: Some(crate::fastnoise_lite::FractalType::Ridged),
                fractal_octaves: Some(3),
                fractal_lacunarity: Some(2.5),
                fractal_gain: Some(0.4),
                rotation_type_3d: Some(crate::fastnoise_lite::RotationType3D::None),
            }
        );
        // Through the main function of a generator: one gradient node, on the
        // output it gives, with everything it had.
        let again = through_main_function(gradient);
        assert!(same_values(gradient, &again), "{again}");
        assert_eq!(through_main_function(&again), again);
        // In 3D, a warp that leaves settings out keeps the library's defaults.
        let three = r#"{"nodes":[{"kind":"NoiseGradient3D","ints":[2,2,-4,5,2,2],"floats":[0.5,12,3,0.25]}]}"#;
        let graph = parse_graph_json(three).expect("the interchange reads");
        assert!(graph.nodes().iter().any(|node| matches!(
            &node.kind,
            NodeKind::NoiseGradient3D { axis: WarpAxis::Z, warp, .. }
                if warp.seed == Some(-4) && warp.amplitude == Some(12.0)
        )));
        // No axis, or a number that is not one: refused.
        assert!(parse_graph_json(r#"{"nodes":[{"kind":"NoiseGradient2D"}]}"#).is_err());
        assert!(parse_graph_json(
            r#"{"nodes":[{"kind":"NoiseGradient2D","ints":[7,0,0,0,1,0],"floats":[0.1,1,2,0.5]}]}"#
        )
        .is_err());
        // Omitted floats retain the noise library's defaults.
        let loose =
            parse_graph_json(r#"{"nodes":[{"kind":"NoiseGradient3D","ints":[0,0,0,0,1,0]}]}"#)
                .expect("the interchange reads");
        assert!(loose.nodes().iter().any(|node| matches!(
            &node.kind,
            NodeKind::NoiseGradient3D { warp, .. } if warp.frequency.is_none() && warp.amplitude.is_none()
        )));
    }
}
