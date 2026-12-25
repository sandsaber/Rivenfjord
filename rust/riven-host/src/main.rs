fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let mode = args.next().unwrap_or_else(|| "play".into());
    let root = args
        .next()
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| ".d1".into());
    if args.next().is_some() {
        return Err("usage: riven-host [play|retry-control|retry-record|retry-resume|twin|twin-time|twin-offset|twin-control|twin-record|twin-resume|drift|drift-wide|drift-control|drift-record|drift-resume|drift-time|drift-wide-time|jam|jam-fixed|jam-control|jam-record|jam-resume|jam-time|jam-fixed-time|flood|flood-control|flood-record|flood-resume|flood-time|flood-full-time|roof|roof-control|roof-record|roof-resume|roof-time|roof-full-time|dig|dig-sync|save-time|save-crash|save-recover|dig-record|dig-resume|dig-time|mine|mine-sync|sync|sync-time|sync-resume|ahead|ahead-time|ahead-resume|record|resume|time|mine-record|mine-resume|mine-time|resident|resident-time] [directory]".into());
    }
    riven_host::run(winit::event_loop::EventLoop::new()?, &root, &mode)
}
