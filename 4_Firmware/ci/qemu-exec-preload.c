/*
 * Every exec of a program of the image, under qemu-user, made an exec of the build machine's qemu
 * on it: a test library of the BUILD MACHINE, never in an image.
 *
 * ci/image-ost.sh compiles it with Buildroot's cross compiler (aarch64), outside the target's root
 * filesystem, checks it is absent from it, and ci/cyclops-image-check.py preloads it (LD_PRELOAD,
 * given to the guest by qemu's -E) in the image's BusyBox that plays the product image's start-up
 * under qemu-user: /etc/init.d/S41cyclops, start-stop-daemon, util-linux's setpriv, the
 * supervisor, /usr/lib/cyclops/run, the liaison, the hand controller, the loggers.
 *
 * Why: under qemu-user, a program of the image cannot execute another program of the image by
 * itself. qemu hands the exec to the build machine's kernel, which runs an aarch64 binary only
 * through a binfmt_misc handler — the `images` runner has none, and no job can register one (#218)
 * — and which reads a script's `#!/bin/sh` as the build machine's /bin/sh, not the image's.
 * ci/shc-restart-preload.c (#221) replaces one exec, the hand controller's /proc/self/exe; the
 * product image's start-up is a chain of them — init script, start-stop-daemon, setpriv, a shell
 * script, setpriv again, the program — so this library replaces every one whose file is in the
 * image's root:
 *
 *   exec(PATH, argv)  ->  execve(QEMU, {QEMU, "-L", ROOT, "-E", "LD_PRELOAD=<its name>",
 *                                       "-E", "CYCLOPS_EXEC_QEMU=QEMU", "-E", "CYCLOPS_EXEC_ROOT=ROOT",
 *                                       "-0", argv[0], ROOT/PATH, argv[1], ...}, envp)
 *
 * - PATH is the guest's path, resolved in ROOT, its links followed inside ROOT (an absolute link
 *   is ROOT's, as the card reads it); a name without a slash is looked for in PATH's directories
 *   inside ROOT (execvp, execvpe, posix_spawnp); /proc/self/exe is the program's own file, which
 *   qemu-user answers with its path in ROOT;
 * - a script (`#!INTERPRETER [ARG]`) is run as the kernel would: the interpreter, resolved in
 *   ROOT the same way, gets [ARG,] the script's guest path and the arguments; the interpreter's
 *   argv[0] is its path as the script names it (BusyBox finds its applet from it);
 * - an ELF file is given to qemu, `-0` keeping argv[0], `-L` the root, `-E` this library and its
 *   two variables, so that the program, and what it executes in its turn, are preloaded again
 *   whatever environment the caller passes (the environment otherwise goes as given);
 * - a file that is not in ROOT does not exist for a program of the image: ENOENT, as the card's
 *   kernel would answer — a shell then tries the next directory of its PATH (BusyBox's ash tries
 *   /bin/id before /usr/bin/id; passed as it is, the build machine's own /bin/id would run, trial
 *   run 2682). A relative path is the only exec left as it is;
 * - the pid does not change: an exec stays an exec, a spawn a spawn.
 *
 * Interposed: execve, execv, execl, execlp, execle, execvp, execvpe, posix_spawn, posix_spawnp — the calls BusyBox's ash
 * and start-stop-daemon, util-linux's setpriv and Rust's std::process::Command (the supervisor)
 * make through the C library. Nothing is allocated on the heap: the arrays are on the stack, so
 * that an exec in the child of a vfork() touches nothing of its parent's.
 *
 * The library is preloaded by its bare name (LD_PRELOAD=cyclops-proof-qemu-exec-preload.so), from the
 * image's /usr/lib, set-user-ID: the supervisor and the shell that starts its processes run with
 * ambient capabilities, in glibc's secure-execution mode, where a preloaded path with a slash is
 * dropped without a word and a bare name is taken from the system's directories only if the file
 * is set-user-ID (ld.so(8)). The copy the proof puts there is in its scratch copy of the image.
 *
 * CYCLOPS_EXEC_TRACE, the absolute path of a file, gets a line each time the library is loaded and
 * for each exec and what it became (appended, whatever the program's own output), and is given again
 * to the next program.
 *
 * __interceptor_vfork, below, is for Qt: qemu-user refuses Qt's vfork (clone with CLONE_VM and
 * CLONE_VFORK, EINVAL), and QProcess uses fork() when it finds that symbol (what it does under ASan),
 * so that OST's ostserver can start its children in the OST-lite image's proof (ci/image-ostlite.sh).
 * Nothing else calls it.
 *
 * CYCLOPS_EXEC_QEMU (the absolute path of the build machine's qemu-aarch64-static) and
 * CYCLOPS_EXEC_ROOT (the image's root on the build machine) must both be absolute: otherwise an
 * exec of a file of the image fails (EINVAL) with a line on stderr — the check fails, it does not
 * pass on the build machine's binfmt_misc.
 *
 * What it does not prove: that the card's kernel executes these files itself, and that the init
 * of the card runs S41cyclops — the card's to show (4_Firmware/image/README.md).
 */

#define _GNU_SOURCE
#include <dlfcn.h>
#include <errno.h>
#include <fcntl.h>
#include <limits.h>
#include <spawn.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include <stdarg.h>
#include <unistd.h>

extern char **environ;

#define QEMU_VARIABLE "CYCLOPS_EXEC_QEMU"
#define ROOT_VARIABLE "CYCLOPS_EXEC_ROOT"
#define TRACE_VARIABLE "CYCLOPS_EXEC_TRACE"
#define MAX_ARGS 512
#define MAX_LINKS 40
#define MAX_SCRIPTS 4

typedef int (*execve_fn)(const char *, char *const[], char *const[]);
typedef int (*spawn_fn)(pid_t *, const char *, const posix_spawn_file_actions_t *,
                        const posix_spawnattr_t *, char *const[], char *const[]);

/* What an exec becomes: the file to execute and its arguments, in the caller's buffers. */
struct plan {
    char qemu_arg[PATH_MAX + 32];
    char trace_arg[PATH_MAX + 32];
    char root_arg[PATH_MAX + 32];
    char preload_arg[PATH_MAX + 32];
    char host[PATH_MAX];                /* the ELF file in ROOT */
    char guest[MAX_SCRIPTS + 1][PATH_MAX];
    char script_arg[MAX_SCRIPTS][PATH_MAX];
    char *argv[MAX_ARGS];
    const char *file;                   /* what to execute: qemu, or the caller's file as it is */
};

static void say(const char *what, const char *detail)
{
    fprintf(stderr, "qemu-exec-preload: %s%s%s\n", what, detail ? ": " : "", detail ? detail : "");
    fflush(stderr);
}

/* The guest's absolute PATH resolved in ROOT, its links followed there: HOST is ROOT + the
 * resolved path. 0, the file exists in ROOT; 1, it does not (a file of the build machine);
 * -1, an error (errno). */
static int resolve(const char *root, const char *path, char host[PATH_MAX])
{
    char todo[PATH_MAX], done[PATH_MAX], link[PATH_MAX], next[PATH_MAX];
    int links = 0;

    if (path[0] != '/') {
        errno = EINVAL;
        return -1;
    }
    if (snprintf(todo, sizeof todo, "%s", path) >= (int)sizeof todo) {
        errno = ENAMETOOLONG;
        return -1;
    }
    done[0] = '\0';
    for (;;) {
        char *rest = todo, *slash;
        int again = 0;

        while (*rest == '/')
            rest++;
        while (*rest) {
            char part[NAME_MAX + 1];
            size_t len;
            struct stat st;

            slash = strchr(rest, '/');
            len = slash ? (size_t)(slash - rest) : strlen(rest);
            if (len > NAME_MAX) {
                errno = ENAMETOOLONG;
                return -1;
            }
            memcpy(part, rest, len);
            part[len] = '\0';
            rest += len;
            while (*rest == '/')
                rest++;
            if (strcmp(part, ".") == 0 || len == 0)
                continue;
            if (strcmp(part, "..") == 0) {
                char *last = strrchr(done, '/');
                if (last)
                    *last = '\0';
                continue;
            }
            if (snprintf(host, PATH_MAX, "%s%s/%s", root, done, part) >= PATH_MAX) {
                errno = ENAMETOOLONG;
                return -1;
            }
            if (lstat(host, &st) != 0)
                return 1;
            if (S_ISLNK(st.st_mode)) {
                ssize_t n = readlink(host, link, sizeof link - 1);
                if (n < 0)
                    return -1;
                link[n] = '\0';
                if (++links > MAX_LINKS) {
                    errno = ELOOP;
                    return -1;
                }
                /* The link, then what was left after it. */
                if (link[0] == '/') {
                    if (snprintf(next, sizeof next, "%s/%s", link, rest) >= (int)sizeof next) {
                        errno = ENAMETOOLONG;
                        return -1;
                    }
                } else if (snprintf(next, sizeof next, "%s/%s/%s", done, link, rest) >= (int)sizeof next) {
                    errno = ENAMETOOLONG;
                    return -1;
                }
                /* An absolute link is ROOT's; a relative one is read from the directory resolved
                 * so far, which NEXT now begins with: either way, start again from ROOT. */
                memcpy(todo, next, sizeof todo);
                done[0] = '\0';
                again = 1;
                break;
            }
            if (strlen(done) + 1 + len >= sizeof done) {
                errno = ENAMETOOLONG;
                return -1;
            }
            strcat(done, "/");
            strcat(done, part);
        }
        if (!again)
            break;
    }
    if (snprintf(host, PATH_MAX, "%s%s", root, done[0] ? done : "/") >= PATH_MAX) {
        errno = ENAMETOOLONG;
        return -1;
    }
    return 0;
}

/* Fills PLAN for an exec of FILE (SEARCH: looked for in PATH when it has no slash) with ARGV.
 * 0: PLAN->file and PLAN->argv are what to execute; -1: errno says why. */
static int make_plan(struct plan *plan, const char *file, int search, char *const argv[])
{
    const char *qemu = getenv(QEMU_VARIABLE), *root = getenv(ROOT_VARIABLE);
    char *const *args = argv;
    size_t root_len, n = 0, i, argc = 0;
    int scripts = 0, found;
    char *front[2 * MAX_SCRIPTS + 1];   /* the interpreters' arguments, before the script's */
    size_t nfront = 0;
    Dl_info self;

    while (argv != NULL && argv[argc] != NULL)
        argc++;
    plan->file = file;
    if (qemu == NULL || qemu[0] != '/' || root == NULL || root[0] != '/') {
        say("CYCLOPS_EXEC_QEMU or CYCLOPS_EXEC_ROOT unset or not absolute; exec refused", file);
        errno = EINVAL;
        return -1;
    }
    root_len = strlen(root);

    /* The guest's path of the file. */
    if (strcmp(file, "/proc/self/exe") == 0) {
        char exe[PATH_MAX];
        ssize_t len = readlink(file, exe, sizeof exe - 1);
        if (len <= 0)
            return -1;
        exe[len] = '\0';
        if (strncmp(exe, root, root_len) != 0 || exe[root_len] != '/') {
            errno = ENOENT;             /* not the image's */
            return -1;
        }
        snprintf(plan->guest[0], PATH_MAX, "%s", exe + root_len);
    } else if (strchr(file, '/') == NULL && search) {
        const char *path = getenv("PATH");
        const char *p;
        if (path == NULL || *path == '\0')
            path = "/bin:/usr/bin";
        found = 0;
        for (p = path; !found;) {
            const char *colon = strchr(p, ':');
            size_t len = colon ? (size_t)(colon - p) : strlen(p);
            char candidate[PATH_MAX], host[PATH_MAX];
            if (len > 0 && p[0] == '/' &&
                snprintf(candidate, sizeof candidate, "%.*s/%s", (int)len, p, file) < (int)sizeof candidate &&
                resolve(root, candidate, host) == 0 && access(host, X_OK) == 0) {
                snprintf(plan->guest[0], PATH_MAX, "%s", candidate);
                found = 1;
            }
            if (!colon)
                break;
            p = colon + 1;
        }
        if (!found) {
            errno = ENOENT;             /* in none of PATH's directories of the image */
            return -1;
        }
    } else if (file[0] == '/') {
        snprintf(plan->guest[0], PATH_MAX, "%s", file);
    } else {
        plan->argv[0] = NULL;           /* a relative path: the build machine's, as it is */
        return 0;
    }

    /* Through the scripts, to the ELF file that runs them. */
    for (;;) {
        char head[PATH_MAX];
        int fd;
        ssize_t len;
        int r = resolve(root, plan->guest[scripts], plan->host);

        if (r < 0)
            return -1;
        if (r > 0) {
            errno = ENOENT;             /* not in the image (or a script's interpreter not there) */
            return -1;
        }
        fd = open(plan->host, O_RDONLY | O_CLOEXEC);
        if (fd < 0)
            return -1;
        len = read(fd, head, sizeof head - 1);
        close(fd);
        if (len < 0)
            return -1;
        head[len] = '\0';
        if (len >= 4 && memcmp(head, "\177ELF", 4) == 0)
            break;
        if (len >= 2 && head[0] == '#' && head[1] == '!') {
            char *s = head + 2, *e, *arg = NULL;
            if (scripts >= MAX_SCRIPTS) {
                errno = ELOOP;
                return -1;
            }
            e = strchr(s, '\n');
            if (e == NULL) {
                errno = ENOEXEC;
                return -1;
            }
            *e = '\0';
            while (*s == ' ' || *s == '\t')
                s++;
            e = s;
            while (*e && *e != ' ' && *e != '\t')
                e++;
            if (*e) {
                *e++ = '\0';
                while (*e == ' ' || *e == '\t')
                    e++;
                if (*e) {
                    char *t = e + strlen(e);
                    while (t > e && (t[-1] == ' ' || t[-1] == '\t' || t[-1] == '\r'))
                        *--t = '\0';
                    arg = e;
                }
            }
            if (*s != '/') {
                errno = ENOEXEC;
                return -1;
            }
            /* argv becomes {INTERPRETER, [ARG,] SCRIPT, argv[1], ...}: the arguments put in front,
             * the latest script's first. */
            {
                char *mine[2];
                size_t k = 0, j;
                snprintf(plan->guest[scripts + 1], PATH_MAX, "%s", s);
                if (arg) {
                    snprintf(plan->script_arg[scripts], PATH_MAX, "%s", arg);
                    mine[k++] = plan->script_arg[scripts];
                }
                if (nfront + k + 1 > sizeof front / sizeof front[0]) {
                    errno = E2BIG;
                    return -1;
                }
                /* The script's own path goes right after its interpreter's arguments. */
                memmove(front + k + 1, front, nfront * sizeof front[0]);
                for (j = 0; j < k; j++)
                    front[j] = mine[j];
                front[k] = plan->guest[scripts];
                nfront += k + 1;
            }
            scripts++;
            continue;
        }
        errno = ENOEXEC;
        return -1;
    }

    if (dladdr((void *)make_plan, &self) == 0 || self.dli_fname == NULL || self.dli_fname[0] != '/') {
        say("cannot tell this library's own path; exec refused", file);
        errno = EINVAL;
        return -1;
    }
    if (argc + nfront + 16 > MAX_ARGS) {
        errno = E2BIG;
        return -1;
    }
    /* Its bare name, as LD_PRELOAD names it: a name with a slash is ignored by a program in
     * secure-execution mode (a process with ambient capabilities, here), a bare name is looked for
     * in the system's library directories, where the proof puts it, set-user-ID (ld.so(8)). */
    {
        const char *base = strrchr(self.dli_fname, '/');
        snprintf(plan->preload_arg, sizeof plan->preload_arg, "LD_PRELOAD=%s", base ? base + 1 : self.dli_fname);
    }
    snprintf(plan->qemu_arg, sizeof plan->qemu_arg, "%s=%s", QEMU_VARIABLE, qemu);
    snprintf(plan->root_arg, sizeof plan->root_arg, "%s=%s", ROOT_VARIABLE, root);
    plan->argv[n++] = (char *)qemu;
    plan->argv[n++] = (char *)"-L";
    plan->argv[n++] = (char *)root;
    plan->argv[n++] = (char *)"-E";
    plan->argv[n++] = plan->preload_arg;
    plan->argv[n++] = (char *)"-E";
    plan->argv[n++] = plan->qemu_arg;
    plan->argv[n++] = (char *)"-E";
    plan->argv[n++] = plan->root_arg;
    if (getenv(TRACE_VARIABLE) != NULL && getenv(TRACE_VARIABLE)[0] == '/') {
        snprintf(plan->trace_arg, sizeof plan->trace_arg, "%s=%s", TRACE_VARIABLE, getenv(TRACE_VARIABLE));
        plan->argv[n++] = (char *)"-E";
        plan->argv[n++] = plan->trace_arg;
    }
    plan->argv[n++] = (char *)"-0";
    /* argv[0]: the interpreter's path as the (outermost) script names it, or the caller's. */
    plan->argv[n++] = scripts > 0 ? plan->guest[scripts] : (argc > 0 ? args[0] : plan->guest[0]);
    plan->argv[n++] = plan->host;
    for (i = 0; i < nfront; i++)
        plan->argv[n++] = front[i];
    for (i = 1; i < argc; i++)
        plan->argv[n++] = args[i];
    plan->argv[n] = NULL;
    plan->file = qemu;
    return 0;
}

/* With CYCLOPS_EXEC_TRACE: one line appended to that file. */
static void trace_line(const char *fmt, const char *a, const char *b)
{
    const char *path = getenv(TRACE_VARIABLE);
    char line[2 * PATH_MAX + 128];
    int fd, n;

    if (path == NULL || path[0] != '/')
        return;
    n = snprintf(line, sizeof line, "qemu-exec-preload[%d, uid %d, euid %d]: ", (int)getpid(), (int)getuid(),
                 (int)geteuid());
    if (n < 0 || n >= (int)sizeof line)
        return;
    snprintf(line + n, sizeof line - n, fmt, a ? a : "", b ? b : "");
    fd = open(path, O_WRONLY | O_APPEND | O_CREAT | O_CLOEXEC, 0666);
    if (fd < 0)
        return;
    if (write(fd, line, strlen(line)) < 0) {
        /* nothing to do: a trace */
    }
    close(fd);
}

static void trace(const char *how, const char *file, const struct plan *plan)
{
    if (plan == NULL || plan->argv[0] == NULL)
        trace_line(how[0] == 's' ? "spawn %s: as it is%s\n" : "exec %s: as it is%s\n", file, NULL);
    else
        trace_line(how[0] == 's' ? "spawn %s: qemu on %s\n" : "exec %s: qemu on %s\n", file, plan->host);
}

__attribute__((constructor)) static void loaded(void)
{
    char exe[PATH_MAX];
    ssize_t len = readlink("/proc/self/exe", exe, sizeof exe - 1);
    exe[len > 0 ? len : 0] = '\0';
    trace_line("loaded in %s%s\n", exe, NULL);
}

static execve_fn real_execve(void)
{
    return (execve_fn)dlsym(RTLD_NEXT, "execve");
}

static int exec_plan(const char *file, int search, char *const argv[], char *const envp[])
{
    struct plan plan;
    execve_fn exec = real_execve();

    if (exec == NULL) {
        errno = ENOSYS;
        return -1;
    }
    if (make_plan(&plan, file, search, argv) != 0) {
        int saved = errno;
        trace_line("exec %s: refused (%s)\n", file, strerror(saved));
        errno = saved;
        return -1;
    }
    trace("exec", file, &plan);
    if (plan.argv[0] == NULL) {
        /* Not the image's: the C library's own, PATH searched if asked. */
        if (search && strchr(file, '/') == NULL) {
            typedef int (*execvpe_fn)(const char *, char *const[], char *const[]);
            execvpe_fn vpe = (execvpe_fn)dlsym(RTLD_NEXT, "execvpe");
            if (vpe == NULL) {
                errno = ENOSYS;
                return -1;
            }
            return vpe(file, argv, envp);
        }
        return exec(file, argv, envp);
    }
    exec(plan.file, plan.argv, envp);
    {
        int saved = errno;
        trace_line("exec %s: the exec of qemu failed (%s)\n", file, strerror(saved));
        errno = saved;
    }
    return -1;
}

int execve(const char *path, char *const argv[], char *const envp[])
{
    return exec_plan(path, 0, argv, envp);
}

int execv(const char *path, char *const argv[])
{
    return exec_plan(path, 0, argv, environ);
}

/* What execl, execlp and execle gather: glibc's own call execve inside the C library, out of
 * reach of this library, as indiserver's execlp of a driver would be. */
static int gather(const char *arg, va_list ap, char **argv)
{
    int i = 0;

    if (arg == NULL) {
        argv[0] = NULL;
        return 0;
    }
    argv[i++] = (char *)arg;
    while (i < MAX_ARGS - 1) {
        char *next = va_arg(ap, char *);
        argv[i++] = next;
        if (next == NULL)
            return 0;
    }
    errno = E2BIG;
    return -1;
}

int execl(const char *path, const char *arg, ...)
{
    char *argv[MAX_ARGS];
    va_list ap;
    int ok;

    va_start(ap, arg);
    ok = gather(arg, ap, argv);
    va_end(ap);
    return ok == 0 ? exec_plan(path, 0, argv, environ) : -1;
}

int execlp(const char *file, const char *arg, ...)
{
    char *argv[MAX_ARGS];
    va_list ap;
    int ok;

    va_start(ap, arg);
    ok = gather(arg, ap, argv);
    va_end(ap);
    return ok == 0 ? exec_plan(file, 1, argv, environ) : -1;
}

int execle(const char *path, const char *arg, ...)
{
    char *argv[MAX_ARGS];
    va_list ap;
    char *const *envp;
    int ok;

    va_start(ap, arg);
    ok = gather(arg, ap, argv);
    if (ok == 0)
        envp = va_arg(ap, char *const *);
    va_end(ap);
    return ok == 0 ? exec_plan(path, 0, argv, envp) : -1;
}

int execvp(const char *file, char *const argv[])
{
    return exec_plan(file, 1, argv, environ);
}

int execvpe(const char *file, char *const argv[], char *const envp[])
{
    return exec_plan(file, 1, argv, envp);
}

static int spawn_plan(pid_t *pid, const char *file, int search, const posix_spawn_file_actions_t *actions,
                      const posix_spawnattr_t *attr, char *const argv[], char *const envp[])
{
    struct plan plan;
    spawn_fn spawn = (spawn_fn)dlsym(RTLD_NEXT, "posix_spawn");
    spawn_fn spawnp = (spawn_fn)dlsym(RTLD_NEXT, "posix_spawnp");

    if (spawn == NULL || spawnp == NULL)
        return ENOSYS;
    if (make_plan(&plan, file, search, argv) != 0)
        return errno;
    trace("spawn", file, &plan);
    if (plan.argv[0] == NULL)
        return (search ? spawnp : spawn)(pid, file, actions, attr, argv, envp);
    return spawn(pid, plan.file, actions, attr, plan.argv, envp);
}

int posix_spawn(pid_t *pid, const char *path, const posix_spawn_file_actions_t *actions,
                const posix_spawnattr_t *attr, char *const argv[], char *const envp[])
{
    return spawn_plan(pid, path, 0, actions, attr, argv, envp);
}

int posix_spawnp(pid_t *pid, const char *file, const posix_spawn_file_actions_t *actions,
                 const posix_spawnattr_t *attr, char *const argv[], char *const envp[])
{
    return spawn_plan(pid, file, 1, actions, attr, argv, envp);
}

/* The symbol QProcess looks for (its presence alone, Qt never calls it here): see above. */
__attribute__((visibility("default"))) pid_t __interceptor_vfork(void)
{
    return fork();
}
