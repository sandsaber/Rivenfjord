extends "res://tools/mine_updates.gd"
## This driver runs unchanged against both demo trees and native libraries.

class Tower extends "res://tools/support_lab.gd":
	func _ready() -> void:
		pass

	func _mode(_volume: RivenVolume) -> bool:
		# Exercise the engine default, including the first index build.
		return true


func _ready() -> void:
	_start.call_deferred()


func _ticks() -> bool:
	report.samples = []
	for cycle in 7:
		mine = RivenMineStream.new()
		mine.focus(0,true)
		clock = 0
		var cost := [0,0]
		for t in range(1,481):
			var edited := BRUSHES.has(t)
			if edited:
				var brush: Array = BRUSHES[t]
				if mine.dig(brush[0],brush[1])<0:
					return false
			var start := Time.get_ticks_usec()
			if not _step():
				return false
			cost[int(edited)] += Time.get_ticks_usec()-start
		if Store.digest(mine)!=report.final_state:
			return false
		report.samples.append(cost)
		await get_tree().process_frame
	return true


func _start() -> void:
	var request := await _request()
	var film := request.y==1
	if request.x==0:
		camera.free()
		var tower := Tower.new()
		tower.socket = socket
		tower.film = film
		tower.audit_projection = true
		tower.report = {"trial":"tower","stages":[],"runs":[],"errors":[]}
		add_child(tower)
		await tower._exercise()
		report = tower.report
		report.failed = not report.errors.is_empty()
	elif request.x==1:
		report.trial = "mine"
		report.failed = not await _replay(-1,film)
		if not film and not report.failed:
			report.failed = not await _ticks()
	else:
		get_tree().quit(2)
		return
	report.platform = OS.get_name()
	_send(-1,JSON.stringify(report).to_utf8_buffer())
	await get_tree().process_frame
	get_tree().quit(int(report.failed))
