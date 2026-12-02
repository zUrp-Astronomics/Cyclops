/*
 * The bench's part `fifo` (ost_bench.py): preloaded into indiserver (LD_PRELOAD), it delays each opening of
 * indiserver's FIFO for reading but the first by OST_BENCH_FIFO_REOPEN_MS milliseconds. indiserver closes its
 * end of the FIFO and opens it again each time it reads an end of file there - each time its last writer
 * closes it (Fifo::read() of INDI's indiserver) -, and between the two the FIFO has no reader: the delay
 * holds that gap open, where it lasts microseconds, so that a writer that opens the FIFO in it is seen to,
 * every time. Each delayed opening is said on indiserver's standard error, which ostserver logs:
 * "ost-bench-fifo: indiserver opens its FIFO again (n), after <ms> ms".
 *
 * OST_BENCH_FIFO is the FIFO's path; without it, or for any other path or mode, open() is libc's own.
 * Built by the part with the machine's cc: cc -shared -fPIC -o fifo_reopen_delay.so fifo_reopen_delay.c -ldl
 */
#define _GNU_SOURCE
#include <dlfcn.h>
#include <fcntl.h>
#include <stdarg.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>

static int openings;

static void delay_if_reopened(const char *path, int flags)
{
    const char *fifo = getenv("OST_BENCH_FIFO");
    if (!fifo || strcmp(path, fifo) != 0 || (flags & O_ACCMODE) != O_RDONLY)
        return;
    if (openings++ == 0)
        return;
    const char *ms = getenv("OST_BENCH_FIFO_REOPEN_MS");
    long delay = ms ? atol(ms) : 0;
    struct timespec wait = {delay / 1000, (delay % 1000) * 1000000L};
    while (nanosleep(&wait, &wait) != 0)
        ;
    fprintf(stderr, "ost-bench-fifo: indiserver opens its FIFO again (%d), after %ld ms\n", openings - 1, delay);
}

static int real_open(const char *name, const char *path, int flags, mode_t mode)
{
    int (*next)(const char *, int, ...) = (int (*)(const char *, int, ...))dlsym(RTLD_NEXT, name);
    return next(path, flags, mode);
}

static mode_t mode_of(int flags, va_list ap)
{
    return (flags & (O_CREAT | O_TMPFILE)) ? (mode_t)va_arg(ap, int) : 0;
}

int open(const char *path, int flags, ...)
{
    va_list ap;
    va_start(ap, flags);
    mode_t mode = mode_of(flags, ap);
    va_end(ap);
    delay_if_reopened(path, flags);
    return real_open("open", path, flags, mode);
}

int open64(const char *path, int flags, ...)
{
    va_list ap;
    va_start(ap, flags);
    mode_t mode = mode_of(flags, ap);
    va_end(ap);
    delay_if_reopened(path, flags);
    return real_open("open64", path, flags, mode);
}
