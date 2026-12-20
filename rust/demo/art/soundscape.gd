extends Node
## Mono PCM synthesized once. Only gains and cue timing change while playing.
const RATE := 11025

var _rng := RandomNumberGenerator.new()
var _wind: AudioStreamPlayer
var _surf: AudioStreamPlayer
var _gull: AudioStreamPlayer
var _drip: AudioStreamPlayer
var _stone: AudioStreamPlayer
var _wood: AudioStreamPlayer
var _place: AudioStreamPlayer
var _foot: AudioStreamPlayer
var _collision: Array[AudioStreamPlayer3D] = []
var _rumble: AudioStreamWAV
var _snap: AudioStreamWAV
var _muted := false
var _time := 0.0
var _next_gull := 9.0
var _next_drip := 1.4


func setup() -> void:
	if _wind != null:
		return
	_rng.seed = 571013
	_wind = _voice(_wash(2.83, false), -80.0, true)
	_surf = _voice(_wash(3.71, true), -80.0, true)
	_gull = _voice(_call(), -32.0)
	_drip = _voice(_drop(), -23.0)
	_stone = _voice(_impact(380.0, 0.46, 19.0), -11.0)
	_wood = _voice(_impact(202.0, 0.29, 23.0), -11.0)
	_place = _voice(_impact(121.0, 0.11, 28.0), -12.0)
	_foot = _voice(_impact(78.0, 0.14, 33.0), -20.0)
	_rumble = _clip(_crumble(false))
	_snap = _clip(_crumble(true))
	for i in 6:
		var spatial := AudioStreamPlayer3D.new()
		spatial.unit_size = 23.0
		spatial.max_distance = 145.0
		spatial.max_db = -5.0
		add_child(spatial)
		_collision.append(spatial)
	if not _muted:
		_wind.play()
		_surf.play()


func advance(delta: float, sea: float, cave: float) -> void:
	if _muted:
		return
	_time += delta
	var outside := 1.0 - cave
	var breeze := 0.79 + 0.14 * sin(0.78 * _time) + 0.07 * sin(1.63 * _time)
	var swell := 0.62 + 0.25 * sin(1.08 * _time) + 0.13 * sin(1.67 * _time)
	var blend := 1.0 - exp(-3.0 * delta)
	_wind.volume_linear = lerpf(_wind.volume_linear, breeze * (0.03 + 0.16 * outside), blend)
	_surf.volume_linear = lerpf(_surf.volume_linear, swell * sea * outside * 0.22, blend)
	_next_gull -= delta * sea * outside
	if _next_gull <= 0.0:
		_play(_gull)
		_next_gull = _rng.randf_range(19.0, 46.0)
	_next_drip -= delta * cave
	if _next_drip <= 0.0:
		_play(_drip)
		_next_drip = _rng.randf_range(1.8, 6.0)


func strike(wood: bool, add: bool) -> void:
	_play(_place if add else (_wood if wood else _stone))


func fracture(point: Vector3, material: int, strength: float, landing: bool) -> void:
	if _muted:
		return
	for voice in _collision:
		if voice.playing:
			continue
		voice.global_position = point
		voice.stream = _snap if material in [2, 7] else _rumble
		voice.volume_db = lerpf(-13., -3., strength)
		voice.pitch_scale = (0.78 if landing else 1.0) * lerpf(1.3, .92, strength)
		voice.play()
		break


func step() -> void:
	_play(_foot)


func set_muted(muted: bool) -> void:
	if _muted == muted:
		return
	_muted = muted
	if _wind == null:
		return
	if muted:
		for voice in get_children():
			voice.stop()
	else:
		_wind.play()
		_surf.play()


func _play(voice: AudioStreamPlayer) -> void:
	if not _muted:
		voice.pitch_scale = _rng.randf_range(0.9, 1.1)
		voice.play()


func _clip(data: PackedByteArray, loop := false) -> AudioStreamWAV:
	var clip := AudioStreamWAV.new()
	clip.format = AudioStreamWAV.FORMAT_16_BITS
	clip.mix_rate = RATE
	clip.data = data
	if loop:
		clip.loop_mode = AudioStreamWAV.LOOP_FORWARD
		clip.loop_end = data.size() >> 1
	return clip


func _voice(data: PackedByteArray, db: float, loop := false) -> AudioStreamPlayer:
	var voice := AudioStreamPlayer.new()
	voice.stream = _clip(data, loop)
	voice.volume_db = db
	add_child(voice)
	return voice


func _wash(seconds: float, waves: bool) -> PackedByteArray:
	var pcm := PackedByteArray()
	var count := int(seconds * RATE)
	pcm.resize(count * 2)
	var low := 0.0
	var air := 0.0
	var cutoff := 0.24 if waves else 0.082
	for i in count:
		var noise := _rng.randf() * 2.0 - 1.0
		low += 0.049 * (noise - low)
		air += cutoff * (noise - air)
		var edge := minf(1.0, mini(i, count - i - 1) / 80.0)
		pcm.encode_s16(i * 2, int((low + air) * 15700.0 * edge))
	return pcm


func _call() -> PackedByteArray:
	var pcm := PackedByteArray()
	var count := int(0.87 * RATE)
	pcm.resize(count * 2)
	var phase := 0.0
	for i in count:
		var t := float(i) / RATE
		var hz := 830.0 - 305.0 * t + 240.0 * sin(PI * pow(t / 0.87, 0.55))
		phase += TAU * (hz + 12.0 * sin(41.0 * t)) / RATE
		var tone := sin(phase) + 0.37 * sin(2.0 * phase) + 0.14 * sin(3.0 * phase)
		pcm.encode_s16(i * 2, int(16500.0 * tone * sin(PI * i / count)))
	return pcm


func _drop() -> PackedByteArray:
	var pcm := PackedByteArray()
	pcm.resize(RATE * 2)
	var phase := 0.0
	for i in RATE:
		var t := float(i) / RATE
		phase += TAU * (1060.0 - 550.0 * exp(-95.0 * t)) / RATE
		var ring := sin(phase) + 0.29 * sin(phase * 1.52)
		var sample := ring * (1.0 - exp(-390.0 * t)) * exp(-21.0 * t)
		# Two short feedback delays soften the tail in the cave.
		if i >= 869:
			sample += 0.32 * pcm.decode_s16((i - 869) * 2) / 18000.0
		if i >= 1433:
			sample += 0.25 * pcm.decode_s16((i - 1433) * 2) / 18000.0
		pcm.encode_s16(i * 2, int(18000.0 * sample))
	return pcm


func _impact(hz: float, grit: float, decay: float) -> PackedByteArray:
	var pcm := PackedByteArray()
	var count := int(7.0 * RATE / decay)
	pcm.resize(count * 2)
	var low := 0.0
	for i in count:
		var t := float(i) / RATE
		low += grit * (_rng.randf() * 2.0 - 1.0 - low)
		var phase := TAU * hz * t * (1.0 - t)
		var body := sin(phase) + 0.43 * sin(2.41 * phase)
		var hit := low + 0.56 * body * exp(-25.0 * t)
		pcm.encode_s16(i * 2, int(17500.0 * hit * minf(t * 600.0, 1.0) * exp(-decay * t)))
	return pcm


# A short crack followed by a low rolling tail with scattered transients.
func _crumble(timber: bool) -> PackedByteArray:
	var rng := RandomNumberGenerator.new()
	rng.seed = 187 if timber else 443
	var pcm := PackedByteArray()
	var samples := int(RATE * (.53 if timber else 1.12))
	pcm.resize(2 * samples)
	var low := 0.0
	var mid := 0.0
	var tick := 0.0
	for i in samples:
		var t := float(i) / RATE
		var noise := rng.randf_range(-1., 1.)
		low += .059 * (noise - low)
		mid += .46 * (noise - mid)
		tick *= .975
		if rng.randf() < .003:
			tick = rng.randf_range(.15, .55)
		var snap := (mid - low) * (exp(-38.0 * t) + tick)
		var tail := low * 3.2 if not timber else .2 * sin(TAU * t * (308. - 164. * t))
		var envelope := exp((-9.0 if timber else -4.7) * t) * minf(1., t * 850.)
		pcm.encode_s16(i * 2, roundi(clampf((snap + tail) * envelope, -.98, .98) * 29500.))
	return pcm
