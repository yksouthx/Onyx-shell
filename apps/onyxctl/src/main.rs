use onyx_core::event::{EventEnvelope, OnyxEvent};
use onyx_pulse::PulseClient;
use std::{
    path::PathBuf,
    time::{Duration, Instant},
};

fn socket_arg() -> PathBuf {
    std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            use std::os::unix::fs::MetadataExt;
            let uid = std::fs::metadata("/proc/self")
                .map(|m| m.uid())
                .unwrap_or_default();
            PathBuf::from(format!("/run/user/{uid}"))
        })
        .join("onyx/pulse.sock")
}
#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let command = args.next().unwrap_or_else(|| "help".into());
    match command.as_str() {
        "ping" => {
            let path = args.next().map(PathBuf::from).unwrap_or_else(socket_arg);
            let client = PulseClient::connect(path, "onyxctl").await?;
            let response = client
                .request("ping", serde_json::Value::Null, Duration::from_secs(2))
                .await?;
            println!("{}", serde_json::to_string_pretty(&response.payload)?);
        }
        "switch" => {
            let id: u32 = args
                .next()
                .ok_or("usage: onyxctl switch WORKSPACE_ID [SOCKET]")?
                .parse()?;
            let path = args.next().map(PathBuf::from).unwrap_or_else(socket_arg);
            let client = PulseClient::connect(path, "onyxctl").await?;
            let event = EventEnvelope::new(
                "onyxctl",
                OnyxEvent::WorkspaceChanged {
                    previous: 0,
                    current: id,
                },
                None,
            );
            client.publish(event, Duration::from_secs(2)).await?;
            println!("workspace {id} event published");
        }
        "watch" => {
            let path = args.next().map(PathBuf::from).unwrap_or_else(socket_arg);
            let client = PulseClient::connect(path, "onyxctl").await?;
            let mut events = client.subscribe_events();
            client
                .subscribe(
                    vec![
                        "workspace_ready".into(),
                        "component_failed".into(),
                        "component_ready".into(),
                    ],
                    Duration::from_secs(2),
                )
                .await?;
            loop {
                let event = events.recv().await?;
                println!("{}", serde_json::to_string(&event)?);
            }
        }
        "bench" => {
            let count: usize = args.next().unwrap_or_else(|| "1000".into()).parse()?;
            if count == 0 || count > 100_000 {
                return Err("benchmark count must be between 1 and 100000".into());
            }
            let path = args.next().map(PathBuf::from).unwrap_or_else(socket_arg);
            let client = PulseClient::connect(path, "onyxctl-bench").await?;
            for _ in 0..20 {
                client
                    .request("ping", serde_json::Value::Null, Duration::from_secs(2))
                    .await?;
            }
            let mut samples = Vec::with_capacity(count);
            let total = Instant::now();
            for _ in 0..count {
                let start = Instant::now();
                client
                    .request("ping", serde_json::Value::Null, Duration::from_secs(2))
                    .await?;
                samples.push(start.elapsed().as_micros() as u64);
            }
            let total_us = total.elapsed().as_micros().max(1) as u64;
            samples.sort_unstable();
            let percentile = |p: usize| samples[((samples.len() - 1) * p) / 100];
            println!(
                "samples={} min_us={} median_us={} p95_us={} p99_us={} max_us={} requests_per_second={:.1}",
                count,
                samples[0],
                percentile(50),
                percentile(95),
                percentile(99),
                samples[samples.len() - 1],
                count as f64 * 1_000_000.0 / total_us as f64
            );
        }
        _ => {
            eprintln!(
                "Usage: onyxctl ping [SOCKET] | switch WORKSPACE_ID [SOCKET] | watch [SOCKET] | bench [COUNT] [SOCKET]"
            );
        }
    }
    Ok(())
}
