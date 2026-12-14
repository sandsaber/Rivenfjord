"""Validate destruction worker windows shared by the runner and report generator."""

import math

COLUMNS = {
    "object_jobs_s": "Jobs/s",
    "object_wait_us": "Mean wait µs",
    "object_execution_us": "Mean work µs",
    "object_queue_peak": "Peak waiting",
    "object_running_peak": "Peak running",
    "object_input_mib": "Peak input MiB",
    "object_pending_mib": "Peak pending MiB",
    "object_taken_mib_s": "Taken MiB/s",
    "object_discarded_mib": "Discarded MiB",
}
TOTALS = ("submitted", "completed", "panicked", "delivery_panics", "rejected_bytes",
          "rejected_full", "queue_wait_us", "execution_us", "produced_mesh_bytes",
          "taken_mesh_bytes", "discarded_mesh_bytes")


def _snapshot(values):
    for field in (*TOTALS, "threads", "queued", "running", "input_bytes", "pending_mesh_bytes",
                  "peak_queued", "peak_running", "peak_input_bytes", "peak_pending_mesh_bytes"):
        value = values.get(field)
        if type(value) not in (int, float) or not math.isfinite(value) or value < 0 or int(value) != value:
            raise ValueError(f"Bad destruction counter {field}")
    if values["submitted"] != sum(values[key] for key in ("queued", "running", "completed", "panicked")):
        raise ValueError("Unbalanced destruction job counts")
    if values["produced_mesh_bytes"] != sum(values[key] for key in (
            "pending_mesh_bytes", "taken_mesh_bytes", "discarded_mesh_bytes")):
        raise ValueError("Unbalanced mesh byte counts")
    for field in ("queued", "running", "input_bytes", "pending_mesh_bytes"):
        if values[field] > values["peak_" + field]:
            raise ValueError(f"Impossible destruction peak for {field}")
    if values["peak_running"] > values["threads"]:
        raise ValueError("More active workers than threads")


def worker_columns(report):
    """Earlier recordings lack an object pool snapshot. Keep their columns absent."""
    if "destruction" not in report:
        return {}
    window = report["destruction"]
    try:
        start, end, delta = window["start"], window["end"], window["delta"]
        seconds = report["wall_seconds"]
        if not math.isfinite(seconds) or seconds <= 0:
            raise ValueError("Invalid destruction interval")
        _snapshot(start)
        _snapshot(end)
        for sample in report.get("samples", []):
            _snapshot(sample["destruction"])
        for field in TOTALS:
            if delta[field] < 0 or delta[field] != end[field] - start[field]:
                raise ValueError(f"Inconsistent destruction delta for {field}")
        if any(delta[key] for key in ("panicked", "delivery_panics", "rejected_full", "rejected_bytes")):
            raise ValueError("Failed or rejected destruction work")
        n = delta["completed"]
        expected = {
            "jobs_per_second": n / seconds,
            "mesh_bytes_per_second": delta["taken_mesh_bytes"] / seconds,
            "mean_queue_wait_us": delta["queue_wait_us"] / n if n else None,
            "mean_execution_us": delta["execution_us"] / n if n else None,
        }
        for field, value in expected.items():
            raw = window[field]
            if value is None:
                if raw is not None:
                    raise ValueError(f"Spurious destruction timing for {field}")
            elif not math.isclose(value, raw, rel_tol=1e-5):
                raise ValueError(f"Inconsistent destruction timing for {field}")
    except (TypeError, KeyError, AttributeError, OverflowError) as exc:
        raise ValueError("Malformed destruction worker report") from exc
    return dict(object_jobs_s=expected["jobs_per_second"], object_wait_us=expected["mean_queue_wait_us"],
                object_execution_us=expected["mean_execution_us"], object_queue_peak=end["peak_queued"],
                object_running_peak=end["peak_running"], object_input_mib=end["peak_input_bytes"] / 2**20,
                object_pending_mib=end["peak_pending_mesh_bytes"] / 2**20,
                object_taken_mib_s=expected["mesh_bytes_per_second"] / 2**20,
                object_discarded_mib=delta["discarded_mesh_bytes"] / 2**20)
