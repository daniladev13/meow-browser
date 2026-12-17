//! Linux x86-64 renderer syscall policy. Install before parsing document bytes.
//! The worker cannot open resources or spawn anything; only its three stdio FDs
//! remain. Windows retains the existing Job Object for trusted local scripts.
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
mod linux {
    use libc::*;
    use std::io;

    fn stmt(code: u32, k: u32) -> sock_filter {
        sock_filter {
            code: code as u16,
            jt: 0,
            jf: 0,
            k,
        }
    }
    fn jump(code: u32, k: u32, jt: u8, jf: u8) -> sock_filter {
        sock_filter {
            code: code as u16,
            jt,
            jf,
            k,
        }
    }
    const LOAD: u32 = BPF_LD | BPF_W | BPF_ABS;
    const EQ: u32 = BPF_JMP | BPF_JEQ | BPF_K;
    const SET: u32 = BPF_JMP | BPF_JSET | BPF_K;
    const RET: u32 = BPF_RET | BPF_K;
    const DENY: u32 = SECCOMP_RET_ERRNO | EPERM as u32;
    const ALLOW: u32 = SECCOMP_RET_ALLOW;

    pub fn enter() -> io::Result<()> {
        let mut code = vec![
            stmt(LOAD, 4),              // seccomp_data.arch
            jump(EQ, 0xc000003e, 1, 0), // AUDIT_ARCH_X86_64
            stmt(RET, SECCOMP_RET_KILL_PROCESS),
            stmt(LOAD, 0), // syscall number, reject x32 ABI
            jump(SET, 0x40000000, 0, 1),
            stmt(RET, DENY),
        ];
        // Restrict the data plane to the existing pipes. fd is argument zero.
        for (sys, fds) in [
            (SYS_read, &[0u32][..]),
            (SYS_write, &[1u32, 2][..]),
            (SYS_writev, &[1u32, 2][..]),
            (SYS_fstat, &[0u32, 1, 2][..]),
        ] {
            code.push(jump(EQ, sys as u32, 0, (fds.len() * 2 + 2) as u8));
            code.push(stmt(LOAD, 16));
            for fd in fds {
                code.push(jump(EQ, *fd, 0, 1));
                code.push(stmt(RET, ALLOW));
            }
            code.push(stmt(RET, DENY));
        }
        // No executable memory and no mapping files. Only anonymous mappings
        // are needed for the non-JIT QuickJS evaluator and allocator.
        code.extend([
            jump(EQ, SYS_mmap as u32, 0, 6),
            stmt(LOAD, 32), // prot
            jump(SET, PROT_EXEC as u32, 3, 0),
            stmt(LOAD, 40), // flags
            jump(SET, MAP_ANONYMOUS as u32, 0, 1),
            stmt(RET, ALLOW),
            stmt(RET, DENY),
            jump(EQ, SYS_mprotect as u32, 0, 4),
            stmt(LOAD, 32),
            jump(SET, PROT_EXEC as u32, 1, 0),
            stmt(RET, ALLOW),
            stmt(RET, DENY),
        ]);
        for sys in [
            SYS_brk,
            SYS_munmap,
            SYS_mremap,
            SYS_madvise,
            SYS_close,
            SYS_futex,
            SYS_clock_gettime,
            SYS_gettimeofday,
            SYS_time,
            SYS_getrandom,
            SYS_getpid,
            SYS_gettid,
            SYS_sched_yield,
            SYS_rt_sigaction,
            SYS_rt_sigprocmask,
            SYS_rt_sigreturn,
            SYS_sigaltstack,
            SYS_exit,
            SYS_exit_group,
        ] {
            code.push(jump(EQ, sys as u32, 0, 1));
            code.push(stmt(RET, ALLOW));
        }
        code.push(stmt(RET, DENY));
        let filter = sock_fprog {
            len: code.len() as u16,
            filter: code.as_mut_ptr(),
        };
        // SAFETY: this is the single-threaded worker. All FDs above stderr
        // can be closed. prctl copies the live BPF program before returning.
        unsafe {
            if syscall(SYS_close_range, 3u32, u32::MAX, 0u32) != 0
                || prctl(PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0) != 0
                || prctl(PR_SET_SECCOMP, SECCOMP_MODE_FILTER, &filter) != 0
            {
                return Err(io::Error::last_os_error());
            }
        }
        Ok(())
    }

    pub fn probe() -> bool {
        // Test only this disposable worker. No resource contents are read.
        unsafe {
            // A descriptor deliberately inherited by the integration test
            // must have been closed before the filter was installed.
            if close(42) != -1 || io::Error::last_os_error().raw_os_error() != Some(EBADF) {
                return false;
            }
            let fd = syscall(
                SYS_openat,
                AT_FDCWD,
                c"/proc/self/status".as_ptr(),
                O_RDONLY,
                0,
            );
            if fd >= 0 {
                close(fd as i32);
                return false;
            }
            if io::Error::last_os_error().raw_os_error() != Some(EPERM) {
                return false;
            }
            let sock = syscall(SYS_socket, AF_INET, SOCK_STREAM, 0);
            if sock >= 0 {
                close(sock as i32);
                return false;
            }
            if io::Error::last_os_error().raw_os_error() != Some(EPERM) {
                return false;
            }
            // Invalid pointers cannot start processes even without the filter.
            for (sys, arg) in [(SYS_execve, 0usize), (SYS_clone3, 0), (SYS_ptrace, 0xffff)] {
                if syscall(sys, arg, 0usize, 0usize, 0usize, 0usize, 0usize) != -1
                    || io::Error::last_os_error().raw_os_error() != Some(EPERM)
                {
                    return false;
                }
            }
            let memory = mmap(
                std::ptr::null_mut(),
                4096,
                PROT_READ | PROT_EXEC,
                MAP_PRIVATE | MAP_ANONYMOUS,
                -1,
                0,
            );
            if memory != MAP_FAILED {
                munmap(memory, 4096);
                return false;
            }
            io::Error::last_os_error().raw_os_error() == Some(EPERM) && syscall(SYS_getpid) > 0
        }
    }
}

pub fn enter() -> Result<(), String> {
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    return linux::enter().map_err(|e| format!("Seccomp: {e}"));
    #[cfg(windows)]
    return windows_mitigations();
    #[cfg(not(any(windows, all(target_os = "linux", target_arch = "x86_64"))))]
    Ok(()) // Only the trusted-local compatibility mode; never remote JS.
}

#[cfg(windows)]
fn windows_mitigations() -> Result<(), String> {
    use windows_sys::Win32::System::Threading::{
        GetCurrentProcess, GetProcessMitigationPolicy, ProcessChildProcessPolicy,
        ProcessDynamicCodePolicy, ProcessExtensionPointDisablePolicy,
        ProcessSystemCallDisablePolicy, SetProcessMitigationPolicy,
    };
    // Each of these policies has a documented DWORD flags layout. Bit 0 is
    // respectively ProhibitDynamicCode, DisallowWin32kSystemCalls,
    // DisableExtensionPoints and NoChildProcessCreation.
    let flags: u32 = 1;
    for (policy, name) in [
        (ProcessDynamicCodePolicy, "dynamic code"),
        (ProcessSystemCallDisablePolicy, "Win32k"),
        (ProcessExtensionPointDisablePolicy, "extension points"),
        (ProcessChildProcessPolicy, "child process"),
    ] {
        let enabled = || {
            let mut applied = 0u32;
            // SAFETY: flags are a synchronous four-byte Windows policy value.
            (unsafe {
                GetProcessMitigationPolicy(
                    GetCurrentProcess(), policy, (&mut applied as *mut u32).cast(), 4,
                )
            }) != 0 && applied & 1 != 0
        };
        if enabled() { continue; }
        // Never silently disable a mitigation on a failed installation.
        if unsafe { SetProcessMitigationPolicy(policy, (&flags as *const u32).cast(), 4) } == 0 {
            let error = std::io::Error::last_os_error();
            if !enabled() {
                return Err(format!("Windows JS mitigation ({name}): {error}"));
            }
        }
        if !enabled() {
            return Err(format!("Не подтверждено ограничение Windows: {name}"));
        }
    }
    Ok(())
}

pub fn label() -> &'static str {
    if cfg!(all(target_os = "linux", target_arch = "x86_64")) {
        "Seccomp"
    } else if cfg!(windows) {
        "Job Object · локальный"
    } else {
        "Локальный режим"
    }
}

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
pub fn probe() -> bool {
    linux::enter().is_ok() && linux::probe()
}
