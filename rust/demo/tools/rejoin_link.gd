extends Node
## Trusted loopback stream. The next process has a separate listener.
const PORT := 42924
var authority := StreamPeerTCP.new()
var failed := false


func open(next_epoch: int, role: int, world: int, epoch: int, tick: int, pending: int) -> bool:
	var until := Time.get_ticks_msec()+15000
	while Time.get_ticks_msec()<until:
		authority = StreamPeerTCP.new()
		if authority.connect_to_host("127.0.0.1",PORT+next_epoch-1)==OK:
			while authority.get_status()==StreamPeerTCP.STATUS_CONNECTING and Time.get_ticks_msec()<until:
				authority.poll()
				await get_tree().process_frame
			if authority.get_status()==StreamPeerTCP.STATUS_CONNECTED:
				authority.set_no_delay(true)
				for value in [role,world,epoch,tick,pending]:
					authority.put_u32(value)
				return true
		await get_tree().create_timer(.08).timeout
	return false


func read_packet(expected_epoch: int) -> PackedByteArray:
	var until := Time.get_ticks_msec()+90000
	var size := 0
	while Time.get_ticks_msec()<until:
		authority.poll()
		if authority.get_status()!=StreamPeerTCP.STATUS_CONNECTED:
			return PackedByteArray()
		if size==0 and authority.get_available_bytes()>=8:
			var version := authority.get_u32()
			size = authority.get_u32()
			if version!=expected_epoch or size<20 or size>2000000:
				failed = true
				return PackedByteArray()
		if size>0 and authority.get_available_bytes()>=size:
			var value := authority.get_data(size)
			if value[0]==OK:
				return value[1]
			return PackedByteArray()
		await get_tree().process_frame
	failed = true
	return PackedByteArray()


func acknowledge(epoch: int, tick: int, command := 0) -> void:
	for word in [epoch, tick, command]:
		authority.put_u32(word)
