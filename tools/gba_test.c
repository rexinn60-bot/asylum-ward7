// Headless GBA tester: runs a ROM through a libretro core (mGBA),
// injects scripted button presses per frame and exports PPM screenshots.
// Build: gcc -O2 -o lrrun gba_test.c -ldl
// Usage: ./lrrun /path/mgba_libretro.so game.gba outdir
#include <dlfcn.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#define ENV_SET_ROTATION 1
#define ENV_GET_OVERSCAN 2
#define ENV_GET_CAN_DUPE 3
#define ENV_SET_MESSAGE 6
#define ENV_SET_PERFORMANCE_LEVEL 8
#define ENV_GET_SYSTEM_DIRECTORY 9
#define ENV_SET_PIXEL_FORMAT 10
#define ENV_SET_INPUT_DESCRIPTORS 11
#define ENV_GET_VARIABLE 15
#define ENV_SET_VARIABLES 16
#define ENV_GET_VARIABLE_UPDATE 17
#define ENV_SET_SUPPORT_NO_GAME 18
#define ENV_GET_LOG_INTERFACE 27
#define ENV_GET_SAVE_DIRECTORY 31

enum { PIX_0RGB1555 = 0, PIX_XRGB8888 = 1, PIX_RGB565 = 2 };
enum { JOYPAD_B = 0, JOYPAD_Y = 1, JOYPAD_SELECT = 2, JOYPAD_START = 3,
       JOYPAD_UP = 4, JOYPAD_DOWN = 5, JOYPAD_LEFT = 6, JOYPAD_RIGHT = 7,
       JOYPAD_A = 8, JOYPAD_X = 9, JOYPAD_L = 10, JOYPAD_R = 11 };

typedef struct { const char *path; const void *data; size_t size; const char *meta; } game_info;
typedef struct { unsigned base_width, base_height, max_width, max_height; float aspect_ratio; } geometry;
typedef struct { geometry geom; double fps; double sample_rate; } av_info;

static void *so;
#define SYM(name) static typeof(&name) p_##name
typedef int (*retro_env_t)(unsigned, void *);
typedef void (*retro_video_t)(const void *, unsigned, unsigned, size_t);
typedef void (*retro_audio_t)(int16_t, int16_t);
typedef size_t (*retro_audio_batch_t)(const int16_t *, size_t);
typedef void (*retro_poll_t)(void);
typedef int16_t (*retro_state_t)(unsigned, unsigned, unsigned, unsigned);

static retro_env_t env_cb;
static retro_video_t video_cb;
static game_info *g_game;

static unsigned pixfmt = PIX_0RGB1555;
static const uint8_t *frame_buf = NULL;
static unsigned frame_w = 240, frame_h = 160;
static size_t frame_pitch = 0;

static unsigned key_mask = 0;

static int16_t input_state(unsigned port, unsigned device, unsigned index, unsigned id) {
    (void)port; (void)device; (void)index;
    if (id > 15) return 0;
    return (key_mask >> id) & 1 ? 1 : 0;
}

static void input_poll(void) {}

static void video_refresh(const void *data, unsigned w, unsigned h, size_t pitch) {
    if (data) {
        frame_buf = (const uint8_t *)data;
        frame_w = w; frame_h = h; frame_pitch = pitch;
    }
}

static long audio_samples = 0;
static unsigned prev_lit = 0, prev_r = 999, prev_g = 999, prev_b = 999;
static int audio_peak = 0;
static size_t audio_batch(const int16_t *d, size_t frames) {
    for (size_t i = 0; i < frames * 2; i++) {
        int v = d[i] < 0 ? -d[i] : d[i];
        if (v > audio_peak) audio_peak = v;
    }
    audio_samples += frames;
    return frames;
}
static void audio_sample(int16_t l, int16_t r) { (void)l; (void)r; }

static int env(unsigned cmd, void *data) {
    switch (cmd) {
    case ENV_GET_OVERSCAN: *(int *)data = 0; return 1;
    case ENV_GET_CAN_DUPE: *(int *)data = 1; return 1;
    case ENV_SET_PIXEL_FORMAT: pixfmt = *(unsigned *)data; return 1;
    case ENV_GET_SYSTEM_DIRECTORY: *(const char **)data = "/tmp"; return 1;
    case ENV_GET_SAVE_DIRECTORY: *(const char **)data = "/tmp"; return 1;
    case ENV_SET_MESSAGE:
    case ENV_SET_PERFORMANCE_LEVEL:
    case ENV_SET_INPUT_DESCRIPTORS:
    case ENV_SET_VARIABLES:
    case ENV_SET_SUPPORT_NO_GAME:
        return 1;
    case ENV_GET_VARIABLE: {
        struct { const char *key; const char *value; } *v = data;
        v->value = NULL;
        return 0;
    }
    case ENV_GET_VARIABLE_UPDATE: *(int *)data = 0; return 1;
    default:
        return 0;
    }
}

static void *sym(const char *n) {
    void *p = dlsym(so, n);
    if (!p) { fprintf(stderr, "missing symbol %s\n", n); exit(1); }
    return p;
}

static void save_ppm(const char *dir, int idx) {
    char path[512];
    snprintf(path, sizeof(path), "%s/frame_%03d.ppm", dir, idx);
    FILE *f = fopen(path, "wb");
    if (!f) { perror("ppm"); return; }
    fprintf(f, "P6\n%u %u\n255\n", frame_w, frame_h);
    for (unsigned y = 0; y < frame_h; y++) {
        for (unsigned x = 0; x < frame_w; x++) {
            uint16_t p;
            if (pixfmt == PIX_XRGB8888)
                p = ((const uint32_t *)frame_buf)[(y * frame_pitch / 4) + x] >> 16;
            else
                p = *(const uint16_t *)(frame_buf + y * frame_pitch + x * 2);
            uint8_t r, g, b;
            if (pixfmt == PIX_RGB565) {
                r = (p >> 11) & 0x1F; g = (p >> 5) & 0x3F; b = p & 0x1F;
                r = (r << 3) | (r >> 2); g = (g << 2) | (g >> 4); b = (b << 3) | (b >> 2);
            } else {
                r = (p >> 10) & 0x1F; g = (p >> 5) & 0x1F; b = p & 0x1F;
                r = (r << 3) | (r >> 2); g = (g << 3) | (g >> 2); b = (b << 3) | (b >> 2);
            }
            fputc(r, f); fputc(g, f); fputc(b, f);
        }
    }
    fclose(f);
    printf("saved %s (%ux%u fmt=%u)\n", path, frame_w, frame_h, pixfmt);
}

struct seg { int from, to; unsigned mask; };
static struct seg script[] = {
    {  0,  40, 0 },
    { 40,  95, 1u << JOYPAD_START },
    { 95, 110, 0 },
    {110, 175, (1u << JOYPAD_A) | (1u << JOYPAD_B) },  /* flashlight on */
    {175, 205, 0 },
    {205, 255, 1u << JOYPAD_LEFT },
    {255, 400, 1u << JOYPAD_UP },
};
static int capture[] = { 2, 10, 30, 50, 70, 90, 120, 160 };

int main(int argc, char **argv) {
    if (argc < 4) { fprintf(stderr, "usage: %s core.so game.gba outdir\n", argv[0]); return 1; }
    so = dlopen(argv[1], RTLD_NOW);
    if (!so) { fprintf(stderr, "%s\n", dlerror()); return 1; }

    void (*retro_init)(void) = sym("retro_init");
    void (*retro_deinit)(void) = sym("retro_deinit");
    unsigned (*retro_api_version)(void) = sym("retro_api_version");
    void (*retro_get_system_info)(void *) = sym("retro_get_system_info");
    void (*retro_get_system_av_info)(av_info *) = sym("retro_get_system_av_info");
    void (*retro_set_environment)(retro_env_t) = sym("retro_set_environment");
    void (*retro_set_video_refresh)(retro_video_t) = sym("retro_set_video_refresh");
    void (*retro_set_audio_sample)(retro_audio_t) = sym("retro_set_audio_sample");
    void (*retro_set_audio_sample_batch)(retro_audio_batch_t) = sym("retro_set_audio_sample_batch");
    void (*retro_set_input_poll)(retro_poll_t) = sym("retro_set_input_poll");
    void (*retro_set_input_state)(retro_state_t) = sym("retro_set_input_state");
    int (*retro_load_game)(game_info *) = sym("retro_load_game");
    void *(*retro_get_memory_data)(unsigned) = sym("retro_get_memory_data");
    void (*retro_run)(void) = sym("retro_run");
    void (*retro_reset)(void) = sym("retro_reset");

    retro_set_environment(env);
    retro_set_video_refresh(video_refresh);
    retro_set_audio_sample(audio_sample);
    retro_set_audio_sample_batch(audio_batch);
    retro_set_input_poll(input_poll);
    retro_set_input_state(input_state);

    retro_init();
    printf("api version: %u\n", retro_api_version());

    game_info gi = { argv[2], NULL, 0, NULL };
    g_game = &gi;
    if (!retro_load_game(&gi)) { fprintf(stderr, "load_game failed\n"); return 2; }

    av_info av;
    retro_get_system_av_info(&av);
    printf("av: %ux%u fps=%.2f sr=%.0f pixfmt=%u\n", av.geom.base_width, av.geom.base_height,
           av.fps, av.sample_rate, pixfmt);

    int segs = sizeof(script) / sizeof(script[0]);
    int caps = sizeof(capture) / sizeof(capture[0]);
    int next_cap = 0;
    int maxf = getenv("MAXF") ? atoi(getenv("MAXF")) : 400;
    for (int f = 0; f < maxf; f++) {
        key_mask = 0;
        for (int s = 0; s < segs && !getenv("IDLE"); s++) {
            if (f >= script[s].from && f < script[s].to) key_mask = script[s].mask;
        }
        retro_run();
        if (getenv("ALL")) {
            unsigned long r = 0, g = 0, b = 0;
            for (unsigned y = 0; y < frame_h; y += 8) {
                const uint16_t *row = (const uint16_t *)(frame_buf + y * frame_pitch);
                for (unsigned x = 0; x < frame_w; x += 8) {
                    unsigned p = row[x];
                    r += (p >> 11) & 0x1F; g += (p >> 5) & 0x3F; b += p & 0x1F;
                }
            }
            const int *iw = (const int *)retro_get_memory_data(2);

            if (f % 20 == 0 && iw) { printf("mem:"); for (int k = 0; k < 64; k++) printf(" %d", iw[k]); printf("\n"); }
            if (f > 250 && f < 300 && iw) { printf("raw:"); for (int k = 0; k < 16; k++) printf(" %d", iw[k]); printf("\n"); }
            if (f > 250 && f < 300 && iw) { printf("io: wait=%d blit=%d flip=%d\n",
                   iw[3]-iw[6], iw[4]-iw[3], iw[5]-iw[4]); }
            printf("f=%d frames=%d dt=%d work=%dms | world=%d spr=%d comp=%d hud=%d\n", f,
                   iw ? iw[0] : -1, iw ? iw[1] : -1, iw ? iw[2] : -1,
                   iw ? (iw[10]-iw[9])/16 : -1, iw ? (iw[11]-iw[10])/16 : -1,
                   iw ? (iw[12]-iw[11])/16 : -1, iw ? (iw[13]-iw[12])/16 : -1);
        }
        {
            static unsigned char prev[240*160];
            unsigned diff = 0;
            for (unsigned y = 0; y < frame_h; y++) {
                const uint16_t *row = (const uint16_t *)(frame_buf + y * frame_pitch);
                for (unsigned x = 0; x < frame_w; x++) {
                    if (prev[y*frame_w+x] != (unsigned char)(row[x] & 0xFF)) { diff++; prev[y*frame_w+x] = (unsigned char)(row[x] & 0xFF); }
                }
            }
            if (diff > 20) printf("f=%d diff=%u\n", f, diff);
        }
        {
            unsigned long r = 0, g = 0, b = 0;
            for (unsigned y = 0; y < frame_h; y += 4) {
                const uint16_t *row = (const uint16_t *)(frame_buf + y * frame_pitch);
                for (unsigned x = 0; x < frame_w; x += 4) {
                    unsigned p = row[x];
                    r += (p >> 11) & 0x1F; g += (p >> 5) & 0x3F; b += p & 0x1F;
                }
            }
            unsigned nr = (unsigned)(r / 2400), ng = (unsigned)(g / 2400), nb = (unsigned)(b / 2400);
            if (0 && (nr != prev_r || ng != prev_g || nb != prev_b))
                printf("f=%d avg=%u,%u,%u\n", f, nr, ng, nb);
            prev_r = nr; prev_g = ng; prev_b = nb;
        }
        if (next_cap < caps && f == capture[next_cap]) {
            save_ppm(argv[3], f);
            next_cap++;
        }
    }
    printf("audio frames=%ld peak=%d\n", audio_samples, audio_peak);
    retro_deinit();
    return 0;
}
