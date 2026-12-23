// Isolate Zstd's sequence splitter. Only use the locked local static library.
#define _POSIX_C_SOURCE 200809L
#define ZSTD_STATIC_LINKING_ONLY
#include <zstd.h>
#include <inttypes.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>

enum { FRAME = 4 * 1024 * 1024 };
enum { LEVEL3, SPLIT, DEEP };
/* Reuse independent contexts like a single writer slot. */
struct trial {
    ZSTD_CCtx *encoder;
    ZSTD_DCtx *decoder;
    unsigned char *reference;
    size_t size;
};

static size_t checked(size_t result) {
    if (ZSTD_isError(result)) {
        fprintf(stderr, "%s\n", ZSTD_getErrorName(result));
        exit(1);
    }
    return result;
}

static uint64_t now(clockid_t clock) {
    struct timespec t;
    if (clock_gettime(clock, &t)) exit(1);
    return (uint64_t)t.tv_sec * 1000000000 + t.tv_nsec;
}

static void configure(ZSTD_CCtx *c, int mode) {
    checked(ZSTD_CCtx_setParameter(c, ZSTD_c_compressionLevel, mode == DEEP ? 9 : 3));
    checked(ZSTD_CCtx_setParameter(c, ZSTD_c_contentSizeFlag, 0));
    if (mode == SPLIT) {
        checked(ZSTD_CCtx_setParameter(c, ZSTD_c_splitAfterSequences, ZSTD_ps_enable));
    }
    if (mode == DEEP) {
        /* 0.14.0 hybrid::refine profile, without eligibility or output caps. */
        checked(ZSTD_CCtx_setParameter(c, ZSTD_c_windowLog, 22));
        checked(ZSTD_CCtx_setParameter(c, ZSTD_c_chainLog, 20));
        checked(ZSTD_CCtx_setParameter(c, ZSTD_c_hashLog, 19));
        checked(ZSTD_CCtx_setParameter(c, ZSTD_c_searchLog, 4));
        checked(ZSTD_CCtx_setParameter(c, ZSTD_c_minMatch, 5));
        checked(ZSTD_CCtx_setParameter(c, ZSTD_c_targetLength, 48));
        checked(ZSTD_CCtx_setParameter(c, ZSTD_c_strategy, ZSTD_btopt));
    }
}

int main(void) {
    if (ZSTD_VERSION_NUMBER != 10600 || ZSTD_versionNumber() != ZSTD_VERSION_NUMBER) {
        fprintf(stderr, "Requires Zstd 1.6.0 headers and library\n");
        return 1;
    }
    static const char *names[] = {"level3", "split", "deep"};
    enum { MODES = 3 };
    struct trial modes[MODES] = {0};
    size_t cap = ZSTD_compressBound(FRAME);
    unsigned char *raw = malloc(FRAME), *packed = malloc(cap), *decoded = malloc(FRAME);
    if (!raw || !packed || !decoded) return 1;
    for (int i = LEVEL3; i < MODES; ++i) {
        struct trial *m = &modes[i];
        m->encoder = ZSTD_createCCtx();
        m->decoder = ZSTD_createDCtx();
        m->reference = malloc(cap);
        if (!m->encoder || !m->decoder || !m->reference) return 1;
        configure(m->encoder, i);
    }

    size_t n, frame = 0;
    while ((n = fread(raw, 1, FRAME, stdin))) {
        /* Exclude round zero from the three position-balanced trials. */
        for (int round = 0; round <= MODES; ++round) {
            for (int pos = 0; pos < MODES; ++pos) {
                int i = (frame + round + pos) % MODES;
                struct trial *m = &modes[i];
                uint64_t t = now(CLOCK_MONOTONIC), cpu = now(CLOCK_THREAD_CPUTIME_ID);
                size_t size = checked(ZSTD_compress2(m->encoder, packed, cap, raw, n));
                uint64_t enc_cpu = now(CLOCK_THREAD_CPUTIME_ID) - cpu;
                uint64_t enc_ns = now(CLOCK_MONOTONIC) - t;
                t = now(CLOCK_MONOTONIC);
                cpu = now(CLOCK_THREAD_CPUTIME_ID);
                size_t got = checked(ZSTD_decompressDCtx(m->decoder, decoded, FRAME, packed, size));
                uint64_t dec_cpu = now(CLOCK_THREAD_CPUTIME_ID) - cpu;
                uint64_t dec_ns = now(CLOCK_MONOTONIC) - t;
                if (got != n || memcmp(decoded, raw, n) != 0) {
                    fprintf(stderr, "Mismatched decoded bytes\n");
                    return 1;
                }
                if (!round) {
                    memcpy(m->reference, packed, size);
                    m->size = size;
                } else if (size != m->size || memcmp(m->reference, packed, size)) {
                    fprintf(stderr, "Output changed between rounds\n");
                    return 1;
                }
                printf("%zu,%zu,%d,%d,%s,%zu,%" PRIu64 ",%" PRIu64 ",%" PRIu64
                       ",%" PRIu64 ",%zu,%zu,yes\n",
                       frame, n, round, pos + 1, names[i], size, enc_ns, dec_ns,
                       enc_cpu, dec_cpu, ZSTD_sizeof_CCtx(m->encoder), ZSTD_sizeof_DCtx(m->decoder));
            }
        }
        ++frame;
        fflush(stdout);
    }
    for (int i = 0; i < MODES; ++i) {
        ZSTD_freeCCtx(modes[i].encoder);
        ZSTD_freeDCtx(modes[i].decoder);
        free(modes[i].reference);
    }
    free(raw);
    free(decoded);
    free(packed);
    return ferror(stdin) || ferror(stdout) || !frame;
}
