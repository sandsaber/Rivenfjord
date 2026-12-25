extends "res://tools/grouping_lab.gd"
## Calibrate on a supported test slab. Only command count, previous loose
## cells and the reload flag are available when the next policy is chosen.
const ARMS := [0,5,8]
const ADAPT := 3
const ORDERS4 := [[0,1,3,2],[1,2,0,3],[2,3,1,0],[3,0,2,1]]
const RESTART := 6
var estimates := []
var penalty := 0.


func _slab() -> Array:
	var a := PackedByteArray()
	a.resize(64*64*64)
	Trace.Palette.box(a,Vector3i(4,0,6),Vector3i(52,12,48),3)
	Trace.Palette.box(a,Vector3i(12,12,18),Vector3i(4,8,4),2)
	Trace.Palette.box(a,Vector3i(10,20,16),Vector3i(8,4,8),5)
	var jobs := []
	for i in 22:
		jobs.append(PackedInt32Array())
	jobs[1] = Trace._box(40,0,7,2,2,2)
	jobs[2] = Trace._box(21,4,18,8,3,8)
	jobs[3] = Trace._box(12,12,18,4,8,4)
	jobs[8] = Trace._box(32,0,8,18,8,18)
	jobs[9] = Trace._box(32,0,8,18,8,18,3)
	jobs[13] = Trace._box(35,0,42,4,4,4)
	jobs[14] = Trace._box(35,0,42,4,4,4,3)
	jobs[15] = Trace._box(5,0,9,47,10,42)
	jobs[16] = Trace._box(5,0,9,47,10,42,3)
	jobs[18] = Trace._box(30,0,20,5,3,10)
	jobs[20] = Trace._box(30,0,20,5,3,10,3)
	return [64,25,a,jobs]


func _workloads() -> Array:
	var bridge: Array = Trace.Palette.trials()[2]
	var batches: Array = bridge[1].duplicate()
	batches.insert(3,PackedInt32Array())
	batches.insert(4,PackedInt32Array())
	batches.append_array([PackedInt32Array(),PackedInt32Array()])
	var spread := Trace.scale_trial(64,8)
	spread[3].append(Trace._box(4,0,6,36,21,32))
	spread[3].append(Trace._box(4,0,6,36,21,32,1))
	spread[3].append(PackedInt32Array())
	return [[64,18,bridge[0],batches],spread]


func _classify(edits: int, loose: int, reload: bool) -> int:
	if reload:
		return 5
	var bound := edits+2*loose
	if bound==0:
		return 0
	if bound<=64:
		return 1
	if bound<=1024:
		return 2
	return 3 if bound<=8192 else 4


func _median(values: Array) -> float:
	var sorted := values.duplicate()
	sorted.sort()
	return (sorted[(sorted.size()-1)/2]+sorted[sorted.size()/2])*.5


func _choose(bucket: int, previous: int) -> int:
	var costs: Array = estimates[bucket]
	var best := previous
	for k in 3:
		if costs[k]<costs[best]:
			best = k
	if costs[previous]-costs[best] > penalty+costs[3]:
		return best
	return previous


func _pass(trace: Array, strategy: int, audit: Array, calibration := false) -> Array:
	var world := _fresh(trace)
	var current := 1
	var loose := 0
	var rows := []
	var begin := Time.get_ticks_usec()
	for i in trace[3].size():
		var edits: PackedInt32Array = trace[3][i]
		var start := Time.get_ticks_usec()
		var bucket := -1
		if strategy==ADAPT:
			bucket = _classify(edits.size(),loose,i==RESTART)
			current = _choose(bucket,current)
		elif strategy==4:
			current = i%3
		else:
			current = strategy
		var r := world.coupled_step(i,edits,ARMS[current],i==RESTART)
		var elapsed := Time.get_ticks_usec()-start
		if r.size()!=19:
			report.failed = true
			return []
		if calibration:
			bucket = _classify(edits.size(),loose,i==RESTART)
		loose = r[3]
		rows.append([current,bucket,elapsed,r])
	var total := Time.get_ticks_usec()-begin
	if not audit.is_empty():
		for i in rows.size():
			if rows[i][3].slice(0,9)!=audit[i]:
				report.failed = true
	return [total,rows]


func _fit() -> void:
	var trace := _slab()
	var start := Time.get_ticks_usec()
	for mode in 3:
		_pass(trace,mode,[],true)
	var bins := []
	for i in 6:
		bins.append([[],[],[]])
	var extra := []
	var switches := 0
	for order in ORDERS4:
		var times := [[],[],[],[]]
		for k in order:
			times[k] = _pass(trace,4 if k==ADAPT else k,[],true)[1]
		for i in trace[3].size():
			for k in 3:
				var entry: Array = times[k][i]
				bins[entry[1]][k].append(entry[2])
			if i:
				var mixed: Array = times[3][i]
				extra.append(mixed[2]-times[mixed[0]][i][2])
				switches += 1
	penalty = maxf(0.,_median(extra))
	for samples in bins:
		var costs := []
		for values in samples:
			costs.append(_median(values))
		var gap := []
		for j in samples[0].size():
			gap.append(absf((samples[1][j]-samples[2][j])-(costs[1]-costs[2])))
		costs.append(_median(gap))
		estimates.append(costs)
	report.fit_us = Time.get_ticks_usec()-start
	report.switch_samples = switches
	report.penalty = penalty
	report.costs = estimates


func _equal(trace: Array) -> Array:
	var worlds := [_fresh(trace),_fresh(trace),_fresh(trace),_fresh(trace)]
	var results := []
	var previous := 1
	var loose := 0
	for i in trace[3].size():
		var edits: PackedInt32Array = trace[3][i]
		previous = _choose(_classify(edits.size(),loose,i==RESTART),previous)
		for k in 4:
			var arm: int = ARMS[previous if k==ADAPT else k]
			var row: PackedInt64Array = worlds[k].coupled_step(i,edits,arm,i==RESTART)
			if row.size()!=19:
				report.failed = true
				return []
			if k==0:
				results.append(row.slice(0,9))
				loose = row[3]
			elif not worlds[k].coupled_matches(worlds[0]) or row.slice(0,9)!=results[i]:
				report.failed = true
	return results


func _start() -> void:
	var request := await _request()
	if request.x<0 or request.x>=3 or request.y!=0:
		get_tree().quit(2)
		return
	report.trial = "run%d" % request.x
	report.platform = OS.get_name()
	_fit()
	var traces := _workloads()
	report.commands = []
	for trace in traces:
		var sizes := []
		for commands in trace[3]:
			sizes.append(commands.size())
		report.commands.append(sizes)
		report.audit.append(_equal(trace))
		await get_tree().process_frame
	for i in 4:
		var order: Array = ORDERS4[(i+request.x)%4]
		var group := []
		for k in traces.size():
			var runs := [[],[],[],[]]
			for strategy in order:
				var result := _pass(traces[k],strategy,report.audit[k])
				var compact := []
				for row in result[1]:
					compact.append(row.slice(0,3))
				runs[strategy] = [result[0],compact]
				await get_tree().process_frame
			group.append(runs)
		report.groups.append([order,group])
	for i in report.audit.size():
		for j in report.audit[i].size():
			report.audit[i][j] = Array(report.audit[i][j])
	_send(-1,JSON.stringify(report).to_utf8_buffer())
	await get_tree().process_frame
	get_tree().quit(int(report.failed))
