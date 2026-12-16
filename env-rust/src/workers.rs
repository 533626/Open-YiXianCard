//! Keep a dedicated search pool on the physical cores assigned to the process.
use rayon::{ThreadPoolBuildError, ThreadPoolBuilder};

pub fn init_search_workers(threads: usize) -> Result<(), ThreadPoolBuildError> {
    let builder = ThreadPoolBuilder::new().num_threads(threads);
    #[cfg(target_os = "linux")]
    if let Some(cpus) = dedicated_cpus(threads) {
        return builder
            .start_handler(move |i| {
                // pid 0 selects only the calling worker. The inherited affinity
                // stays in force if the host changes the cpuset during startup.
                unsafe {
                    let mut mask = std::mem::zeroed();
                    libc::CPU_SET(cpus[i], &mut mask);
                    libc::sched_setaffinity(0, std::mem::size_of_val(&mask), &mask);
                }
            })
            .build_global();
    }
    builder.build_global()
}

#[cfg(target_os = "linux")]
fn dedicated_cpus(threads: usize) -> Option<Vec<usize>> {
    if threads < 2
        || threads > rayon::max_num_threads()
        || std::env::var_os("YIXIAN_PIN_WORKERS").as_deref() == Some(std::ffi::OsStr::new("0"))
    {
        return None;
    }
    let cpus = unsafe {
        let mut mask = std::mem::zeroed();
        if libc::sched_getaffinity(0, std::mem::size_of_val(&mask), &mut mask) != 0 {
            return None;
        }
        (0..libc::CPU_SETSIZE as usize)
            .filter(|&cpu| libc::CPU_ISSET(cpu, &mask))
            .collect::<Vec<_>>()
    };
    if cpus.len() != threads {
        return None;
    }
    let mut cores = std::collections::HashSet::new();
    for cpu in &cpus {
        let path = format!("/sys/devices/system/cpu/cpu{cpu}/topology/thread_siblings_list");
        if !cores.insert(std::fs::read_to_string(path).ok()?) {
            return None;
        }
    }
    Some(cpus)
}
