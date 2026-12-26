use super::{Images, Result, libc::*};
use landlock::{
    ABI, Access, AccessFs, CompatLevel, Compatible, PathBeneath, PathFd, Ruleset, RulesetAttr,
    RulesetCreatedAttr, RulesetStatus,
};
use seccompy::{
    Filter,
    FilterAction::{self, Allow, UserNotif},
    FilterArgs, FilterWithListenerFlags,
    bpf::{
        BpfInstruction,
        primitive::{Condition, Operand, Size},
        statement::{IfCondition, if_statement, load_input},
    },
    seccomp_bpf::statement::{load_syscall, return_action},
};
use std::os::fd::OwnedFd;

const REFUSE: FilterAction = FilterAction::Errno {
    errno: EPERM as u16,
};

pub(super) fn install(images: Images) -> Result<OwnedFd> {
    seccompy::set_no_new_privileges()?;
    // Shell and interpreter can execute, but no direct workspace access
    // or direct path mutation is available to this process or descendants.
    let rights = AccessFs::Execute | AccessFs::ReadFile;
    let rules = Ruleset::default()
        .set_compatibility(CompatLevel::HardRequirement)
        .handle_access(AccessFs::from_all(ABI::V3))?
        .create()?
        .add_rule(PathBeneath::new(PathFd::new("/usr")?, rights))?;
    let rules = match images {
        Images::System => rules,
        #[cfg(feature = "test-support")]
        Images::SystemAndProcessFixture => {
            rules.add_rule(PathBeneath::new(PathFd::new("/proc/self/exe")?, rights))?
        }
    };
    if rules.restrict_self()?.ruleset != RulesetStatus::FullyEnforced {
        return Err("incomplete Landlock policy".into());
    }
    let mut filter = Filter::new(FilterArgs {
        default_action: REFUSE,
        arch_mismatch_action: FilterAction::KillProcess,
        ..Default::default()
    });
    let mut group = |calls: &[c_long], action| {
        filter.add_syscall_group(&calls.iter().map(|n| *n as u32).collect::<Vec<_>>(), action);
    };
    group(
        &[
            SYS_read,
            SYS_pread64,
            SYS_write,
            SYS_readv,
            SYS_writev,
            SYS_lseek,
            SYS_close,
            SYS_close_range,
            SYS_fcntl,
            SYS_dup,
            SYS_dup3,
            SYS_pipe2,
            SYS_getdents64,
            SYS_chdir,
            SYS_fchdir,
            SYS_getcwd,
            SYS_newfstatat,
            SYS_fstat,
            SYS_statx,
            SYS_faccessat,
            SYS_faccessat2,
            SYS_fsync,
            SYS_fdatasync,
            SYS_ftruncate,
            SYS_copy_file_range,
            SYS_sendfile,
            SYS_brk,
            SYS_mmap,
            SYS_munmap,
            SYS_madvise,
            SYS_mprotect,
            SYS_mremap,
            SYS_rt_sigaction,
            SYS_rt_sigreturn,
            SYS_rt_sigprocmask,
            SYS_sigaltstack,
            SYS_rt_sigsuspend,
            SYS_rt_sigtimedwait,
            SYS_restart_syscall,
            SYS_exit,
            SYS_exit_group,
            SYS_clone,
            SYS_wait4,
            SYS_waitid,
            SYS_execve,
            SYS_set_tid_address,
            SYS_set_robust_list,
            SYS_rseq,
            SYS_futex,
            SYS_getrandom,
            SYS_getuid,
            SYS_geteuid,
            SYS_getgid,
            SYS_getegid,
            SYS_getgroups,
            SYS_umask,
            SYS_getpid,
            SYS_getppid,
            SYS_gettid,
            SYS_getpgid,
            SYS_getsid,
            SYS_clock_gettime,
            SYS_clock_getres,
            SYS_clock_nanosleep,
            SYS_nanosleep,
            SYS_gettimeofday,
            SYS_times,
            SYS_getrusage,
            SYS_uname,
            SYS_sysinfo,
            SYS_sched_yield,
            SYS_sched_getaffinity,
            SYS_pselect6,
            SYS_ppoll,
            SYS_getsockname,
            SYS_getpeername,
            SYS_getsockopt,
            SYS_recvfrom,
            SYS_sendto,
            SYS_shutdown,
            SYS_getrlimit,
            // Required only during the trusted setup. The second filter
            // disables both before any external program can run.
            SYS_seccomp,
            SYS_sendmsg,
        ],
        Allow,
    );
    #[cfg(target_arch = "x86_64")]
    group(
        &[
            SYS_access,
            SYS_fork,
            SYS_vfork,
            SYS_getpgrp,
            SYS_stat,
            SYS_lstat,
            SYS_dup2,
            SYS_pipe,
            SYS_arch_prctl,
            SYS_poll,
            SYS_select,
            SYS_time,
            SYS_getdents,
        ],
        Allow,
    );
    group(
        &[SYS_clone3],
        FilterAction::Errno {
            errno: ENOSYS as u16,
        },
    );
    group(
        &[
            SYS_readlinkat,
            SYS_openat,
            SYS_renameat,
            SYS_renameat2,
            SYS_mkdirat,
            SYS_unlinkat,
            SYS_socket,
            SYS_connect,
        ],
        UserNotif,
    );
    #[cfg(target_arch = "x86_64")]
    group(
        &[
            SYS_readlink,
            SYS_open,
            SYS_rename,
            SYS_mkdir,
            SYS_unlink,
            SYS_rmdir,
        ],
        UserNotif,
    );
    Ok(seccompy::set_filter_with_listener(
        FilterWithListenerFlags {
            ignore_non_fatal_signals: true,
            ..Default::default()
        },
        &filter.compile()?,
    )?)
}

// The first filter enforces the architecture and syscall allowlist. This
// second, stricter filter covers scalar arguments only. No pointer access.
pub(super) fn finish() -> Result<()> {
    let mut program = vec![load_syscall()];
    for syscall in [SYS_sendmsg, SYS_seccomp] {
        program.extend(
            if_statement(IfCondition::eq(syscall as u32), vec![return_action(REFUSE)])
                .ok_or("invalid setup filter")?,
        );
    }
    // Permit ordinary shell duplication and descriptor flags. In particular
    // do not let fcntl request delivery of signals to unrelated processes.
    let mut commands = vec![load_input(
        Size::Word,
        std::mem::offset_of!(seccomp_data, args) as u32 + 8,
    )];
    for cmd in [F_GETFD, F_SETFD, F_GETFL, F_DUPFD, F_DUPFD_CLOEXEC] {
        commands.extend(
            if_statement(IfCondition::eq(cmd as u32), vec![return_action(Allow)])
                .ok_or("invalid descriptor filter")?,
        );
    }
    commands.push(return_action(REFUSE));
    program.extend(
        if_statement(IfCondition::eq(SYS_fcntl as u32), commands)
            .ok_or("invalid descriptor filter")?,
    );
    // The image query requires one runnable task per address space.
    // Ordinary fork copies it. Only the blocking vfork form may share it.
    let fork = CLONE_CHILD_SETTID | CLONE_CHILD_CLEARTID | SIGCHLD;
    for (syscall, index, bits) in [(SYS_clone, 0, fork as u32), (SYS_sendto, 4, 0)] {
        // Only connected sends, never caller-provided destinations.
        let mut checks = Vec::new();
        for (offset, forbidden) in [(4, u32::MAX), (0, !bits)] {
            let arg = std::mem::offset_of!(seccomp_data, args) as u32 + index * 8 + offset;
            checks.push(load_input(Size::Word, arg));
            if syscall == SYS_clone && offset == 0 {
                // High bits have already been rejected.
                let vfork = (CLONE_VM | CLONE_VFORK | SIGCHLD) as u32;
                checks.extend(
                    if_statement(IfCondition::eq(vfork), vec![return_action(Allow)])
                        .ok_or("vfork filter")?,
                );
            }
            let test = IfCondition {
                condition: Condition::BitSet,
                operand: Operand::Immediate,
                data: forbidden,
            };
            checks
                .extend(if_statement(test, vec![return_action(REFUSE)]).ok_or("argument filter")?);
        }
        checks.push(return_action(Allow));
        program.extend(
            if_statement(IfCondition::eq(syscall as u32), checks)
                .ok_or("invalid syscall filter")?,
        );
    }
    program.push(return_action(Allow));
    let code: Vec<_> = program.into_iter().map(BpfInstruction::from).collect();
    Ok(seccompy::set_filter(Default::default(), &code)?)
}
