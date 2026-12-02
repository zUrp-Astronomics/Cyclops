/*
 * SOURCE: cyclops — 4_Firmware/ci/shc-restart-preload.c, the hand controller's restart under qemu-user, a test library
 * AUTHOR: engineer
 * DATE: 2026-10-18 (#221)
 * STATUS: active
 *
 * A shared library of the BUILD MACHINE's test, never in an image: ci/image-shc.sh compiles it with
 * Buildroot's cross compiler (aarch64), outside the target's root filesystem, checks it is absent
 * from it, and preloads it (LD_PRELOAD, given to the guest by qemu's -E) in the image's hand
 * controller run under qemu-user by ci/shc-line-check.py.
 *
 * Why: the hand controller restarts by execv("/proc/self/exe", args)
 * (shc_cyclops_teenastro/src/main.cpp, program::restart). Under qemu-user, qemu hands that exec to
 * the host's kernel with the program's own path, an aarch64 binary, which the kernel runs only
 * through an aarch64 binfmt_misc handler on the host: there is none on the `images` runner, and no
 * job can register one (#218: its Docker is rootless). The host's kernel does run, natively, a host
 * binary executed from qemu-user (as ci/image-phd2.sh relies on for Xvfb's /bin/sh). So this
 * library replaces that one exec by the exec of the host's qemu on the same binary, with the same
 * arguments and the same environment:
 *
 *   execv("/proc/self/exe", argv)  ->  execve(QEMU, {QEMU, "-0", argv[0], EXE, argv[1], ...}, environ)
 *
 * QEMU is the variable CYCLOPS_SHC_RESTART_QEMU, the absolute path of the host's
 * qemu-aarch64-static; EXE is what readlink("/proc/self/exe") answers, which qemu-user answers with
 * the guest binary's path on the host (the very file it would have executed); "-0" keeps the
 * program's argv[0]. The environment is the program's own (the restart counter it sets,
 * QEMU_LD_PREFIX for the image's libraries, LD_PRELOAD and CYCLOPS_SHC_RESTART_QEMU themselves),
 * so that the restarted program is preloaded again.
 *
 * Only an exec of exactly "/proc/self/exe" is replaced, through execv or execve; any other exec,
 * and those two on any other path, go to the C library's own functions as they are. Unset or not
 * an absolute path, CYCLOPS_SHC_RESTART_QEMU makes the exec of /proc/self/exe fail (EINVAL), with
 * a line on stderr: the check fails, it does not pass on the host's binfmt_misc.
 *
 * It does not prove that the ARM kernel executes /proc/self/exe itself: that is the card's to show.
 */

#define _GNU_SOURCE
#include <dlfcn.h>
#include <errno.h>
#include <limits.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

extern char **environ;

#define SELF "/proc/self/exe"
#define QEMU_VARIABLE "CYCLOPS_SHC_RESTART_QEMU"

typedef int (*execve_fn)(const char *, char *const[], char *const[]);
typedef int (*execv_fn)(const char *, char *const[]);

static execve_fn real_execve(void)
{
    return (execve_fn)dlsym(RTLD_NEXT, "execve");
}

/* The exec of SELF, replaced by that of the host's qemu on the same binary. */
static int restart_under_qemu(char *const argv[], char *const envp[])
{
    const char *qemu = getenv(QEMU_VARIABLE);
    char exe[PATH_MAX];
    ssize_t len;
    size_t argc = 0, i, n = 0;
    char **args;
    execve_fn exec = real_execve();

    if (qemu == NULL || qemu[0] != '/') {
        fprintf(stderr, "shc-restart-preload: %s is %s: not the absolute path of the host's qemu; exec of %s refused\n",
                QEMU_VARIABLE, qemu == NULL ? "unset" : "not an absolute path", SELF);
        errno = EINVAL;
        return -1;
    }
    len = readlink(SELF, exe, sizeof exe - 1);
    if (len <= 0) {
        fprintf(stderr, "shc-restart-preload: readlink(%s) failed (%s); exec refused\n", SELF, strerror(errno));
        return -1;
    }
    exe[len] = '\0';
    if (exec == NULL) {
        fprintf(stderr, "shc-restart-preload: the C library's execve not found; exec refused\n");
        errno = ENOSYS;
        return -1;
    }
    while (argv != NULL && argv[argc] != NULL)
        argc++;
    args = calloc(argc + 5, sizeof *args);
    if (args == NULL)
        return -1;
    args[n++] = (char *)qemu;
    if (argc > 0) {
        args[n++] = (char *)"-0";
        args[n++] = argv[0];
    }
    args[n++] = exe;
    for (i = 1; i < argc; i++)
        args[n++] = argv[i];
    args[n] = NULL;
    fprintf(stderr, "shc-restart-preload: exec of %s replaced by %s on %s, the same arguments and environment\n",
            SELF, qemu, exe);
    fflush(stderr);
    exec(qemu, args, envp);
    {
        int saved = errno;
        fprintf(stderr, "shc-restart-preload: exec of %s failed (%s)\n", qemu, strerror(saved));
        free(args);
        errno = saved;
    }
    return -1;
}

int execve(const char *path, char *const argv[], char *const envp[])
{
    execve_fn exec;

    if (strcmp(path, SELF) == 0)
        return restart_under_qemu(argv, envp);
    exec = real_execve();
    if (exec == NULL) {
        errno = ENOSYS;
        return -1;
    }
    return exec(path, argv, envp);
}

int execv(const char *path, char *const argv[])
{
    execv_fn exec;

    if (strcmp(path, SELF) == 0)
        return restart_under_qemu(argv, environ);
    exec = (execv_fn)dlsym(RTLD_NEXT, "execv");
    if (exec == NULL) {
        errno = ENOSYS;
        return -1;
    }
    return exec(path, argv);
}
