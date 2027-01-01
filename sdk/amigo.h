/* amigo.h — C bindings for Amigo carts.
 *
 * Build (clang):
 *   clang --target=wasm32 -O2 -nostdlib -Wl,--no-entry \
 *         -Wl,--export=init -Wl,--export=update -Wl,--export=draw \
 *         -Wl,--allow-undefined -o cart.wasm cart.c
 *
 * Colours are uint32_t: a palette index in indexed mode, 0xRRGGBBAA in RGBA mode.
 */
#ifndef AMIGO_H
#define AMIGO_H
#include <stdint.h>

#define AMIGO_IMPORT(name) __attribute__((import_module("amigo"), import_name(#name)))

enum { AMIGO_INDEXED = 0, AMIGO_RGBA = 1, AMIGO_GL = 2 /* RGBA, with the 3D drawn by the graphics card */ };
enum { BTN_LEFT, BTN_RIGHT, BTN_UP, BTN_DOWN, BTN_A, BTN_B, BTN_X, BTN_Y, BTN_START, BTN_SELECT };
enum { FLIP_X = 1, FLIP_Y = 2, ROT_90 = 4 };
enum { BLEND_REPLACE, BLEND_ALPHA, BLEND_ADD, BLEND_MULTIPLY };
enum { FONT_8X8 = 0, FONT_MICRO = 1, FONT_SMALL = 2 };

/* system */
AMIGO_IMPORT(set_mode)   int32_t set_mode(int32_t w, int32_t h, int32_t mode);
AMIGO_IMPORT(width)      int32_t width(void);
AMIGO_IMPORT(height)     int32_t height(void);
AMIGO_IMPORT(color_mode) int32_t color_mode(void);
AMIGO_IMPORT(set_fps)    void    set_fps(int32_t fps);
AMIGO_IMPORT(time)       double  time(void);
AMIGO_IMPORT(frame)      int32_t frame(void);
AMIGO_IMPORT(random)     int32_t random(void);
AMIGO_IMPORT(quit)       void    quit(void);
AMIGO_IMPORT(trace)      void    trace(const char *s, int32_t len);
AMIGO_IMPORT(save)       int32_t save(const void *data, int32_t len);
AMIGO_IMPORT(load)       int32_t load(void *buf, int32_t cap);

/* playing together by a link; see "Playing together" in the README */
AMIGO_IMPORT(net_open)   void    net_open(int32_t open);
AMIGO_IMPORT(net_seats)  int32_t net_seats(void);
AMIGO_IMPORT(net_me)     int32_t net_me(void);
AMIGO_IMPORT(net_token)  int32_t net_token(int32_t seat);
AMIGO_IMPORT(net_send)   int32_t net_send(const void *data, int32_t len);
AMIGO_IMPORT(net_read)   int32_t net_read(int32_t seat, void *buf, int32_t cap);
AMIGO_IMPORT(net_pending) int32_t net_pending(void);
AMIGO_IMPORT(net_spare)  int32_t net_spare(void);
AMIGO_IMPORT(net_hand)   void    net_hand(int32_t kind, const void *data, int32_t len);
AMIGO_IMPORT(net_take)   int32_t net_take(void *buf, int32_t cap);
AMIGO_IMPORT(net_ready)  void    net_ready(void);
AMIGO_IMPORT(net_check)  void    net_check(int32_t hash);

/* draw state */
AMIGO_IMPORT(cls)           void cls(uint32_t c);
AMIGO_IMPORT(clip)          void clip(int32_t x, int32_t y, int32_t w, int32_t h);
AMIGO_IMPORT(noclip)        void noclip(void);
AMIGO_IMPORT(camera)        void camera(int32_t x, int32_t y);
AMIGO_IMPORT(pattern)       void pattern(uint32_t bits);
AMIGO_IMPORT(pattern_alt)   void pattern_alt(uint32_t bits, uint32_t alt);
AMIGO_IMPORT(blend)         void blend(int32_t mode);
AMIGO_IMPORT(pal)           void pal(uint32_t from, uint32_t to);
AMIGO_IMPORT(palt)          void palt(uint32_t c, int32_t transparent);
AMIGO_IMPORT(pal_reset)     void pal_reset(void);
AMIGO_IMPORT(palette_set)   void palette_set(uint32_t i, uint32_t rgb);
AMIGO_IMPORT(palette_get)   uint32_t palette_get(uint32_t i);
AMIGO_IMPORT(palette_reset) void palette_reset(void);
AMIGO_IMPORT(palette_load)  void palette_load(const uint32_t *rgb, int32_t count);
AMIGO_IMPORT(font)          void font(int32_t id, int32_t scale);

/* primitives */
AMIGO_IMPORT(pset)        void pset(int32_t x, int32_t y, uint32_t c);
AMIGO_IMPORT(points)      void points(const int32_t *xyc, int32_t n); /* n of {x, y, colour} */
AMIGO_IMPORT(pget)        uint32_t pget(int32_t x, int32_t y);
AMIGO_IMPORT(line)        void line(int32_t x0, int32_t y0, int32_t x1, int32_t y1, uint32_t c);
AMIGO_IMPORT(rect)        void rect(int32_t x, int32_t y, int32_t w, int32_t h, uint32_t c);
AMIGO_IMPORT(rectfill)    void rectfill(int32_t x, int32_t y, int32_t w, int32_t h, uint32_t c);
AMIGO_IMPORT(rrect)       void rrect(int32_t x, int32_t y, int32_t w, int32_t h, int32_t r, uint32_t c);
AMIGO_IMPORT(rrectfill)   void rrectfill(int32_t x, int32_t y, int32_t w, int32_t h, int32_t r, uint32_t c);
AMIGO_IMPORT(circ)        void circ(int32_t x, int32_t y, int32_t r, uint32_t c);
AMIGO_IMPORT(circfill)    void circfill(int32_t x, int32_t y, int32_t r, uint32_t c);
AMIGO_IMPORT(ellipse)     void ellipse(int32_t x, int32_t y, int32_t rx, int32_t ry, uint32_t c);
AMIGO_IMPORT(ellipsefill) void ellipsefill(int32_t x, int32_t y, int32_t rx, int32_t ry, uint32_t c);
AMIGO_IMPORT(tri)         void tri(int32_t x0, int32_t y0, int32_t x1, int32_t y1, int32_t x2, int32_t y2, uint32_t c);
AMIGO_IMPORT(trifill)     void trifill(int32_t x0, int32_t y0, int32_t x1, int32_t y1, int32_t x2, int32_t y2, uint32_t c);
AMIGO_IMPORT(poly)        void poly(const int32_t *xy, int32_t n, uint32_t c);
AMIGO_IMPORT(polyfill)    void polyfill(const int32_t *xy, int32_t n, uint32_t c);
AMIGO_IMPORT(gradient)    void gradient(int32_t x, int32_t y, int32_t w, int32_t h, uint32_t c0, uint32_t c1, int32_t vertical);

/* text */
AMIGO_IMPORT(text)       int32_t text(const char *s, int32_t len, int32_t x, int32_t y, uint32_t c);
AMIGO_IMPORT(text_width) int32_t text_width(const char *s, int32_t len);

/* images: bpp is 1, 2, 4, 8 (palette indices, packed MSB-first) or 32 (R,G,B,A bytes) */
AMIGO_IMPORT(blit)     void blit(const void *px, int32_t bpp, int32_t w, int32_t h, int32_t x, int32_t y, int32_t flags);
AMIGO_IMPORT(blit_ex)  void blit_ex(const void *px, int32_t bpp, int32_t stride,
                                    int32_t sx, int32_t sy, int32_t sw, int32_t sh,
                                    int32_t dx, int32_t dy, int32_t dw, int32_t dh, int32_t flags);
/* textured shapes: `m` is an affine matrix {a, b, c, d, tx, ty} (x' = a*x + c*y + tx,
   y' = b*x + d*y + ty); `tint` is 0xRRGGBBAA multiplied into the texture.
   flags: AMIGO_FLIP_X, AMIGO_FLIP_Y, plus these two. */
enum { AMIGO_TEX_LINEAR = 8, AMIGO_TEX_REPEAT = 16 };
AMIGO_IMPORT(blit_xf)  void blit_xf(const void *px, int32_t bpp, int32_t stride,
                                    int32_t sx, int32_t sy, int32_t sw, int32_t sh,
                                    const float m[6], uint32_t tint, int32_t flags);
AMIGO_IMPORT(tex_poly) void tex_poly(const void *px, int32_t bpp, int32_t w, int32_t h,
                                     const float *uv, int32_t n, const float m[6], uint32_t tint, int32_t flags);
AMIGO_IMPORT(tex_tris) void tex_tris(const void *px, int32_t bpp, int32_t w, int32_t h,
                                     const float *xyuv, int32_t n, uint32_t tint, int32_t flags);
AMIGO_IMPORT(sheet)    void sheet(const void *px, int32_t bpp, int32_t w, int32_t h, int32_t cw, int32_t ch);
AMIGO_IMPORT(spr)      void spr(int32_t n, int32_t x, int32_t y, int32_t flags);
AMIGO_IMPORT(spr_ex)   void spr_ex(int32_t n, int32_t x, int32_t y, int32_t cw, int32_t ch, int32_t scale, int32_t flags);
AMIGO_IMPORT(map)      void map(const uint8_t *tiles, int32_t map_w, int32_t mx, int32_t my, int32_t mw, int32_t mh,
                                int32_t dx, int32_t dy, int32_t empty);
/* light maps: spreads the light each cell of a w by h grid gives off (r, g, b floats; 1 is
   full) to its neighbours, times each cell's own `fade` per step, and writes RGBA pixels on
   top of `ambient` (0xRRGGBB). Stretch them over the screen with blit_xf, AMIGO_TEX_LINEAR
   and multiply blending. */
AMIGO_IMPORT(lightmap) void lightmap(const float *rgb, const float *fade, uint32_t *out, int32_t w, int32_t h, uint32_t ambient);
AMIGO_IMPORT(fb_write) void fb_write(const void *buf);
AMIGO_IMPORT(fb_read)  void fb_read(void *buf);

/* 3D: solid shapes that hide one another. Matrices are 16 floats laid out as in OpenGL.
   Each frame starts with no view, lamps or fog, so set them every frame, the view first. */
enum {
    AMIGO_D3_UNLIT = 32, AMIGO_D3_NO_FOG = 64, AMIGO_D3_TWO_SIDED = 128,
    AMIGO_D3_GHOST = 256,  /* hidden by what is nearer, but hides nothing */
    AMIGO_D3_ON_TOP = 512  /* not hidden by anything */
};
typedef struct { float x, y, z, u, v; uint32_t rgba; } amigo_corner;
typedef struct { float x, y, z, size; uint32_t faces, rgba; } amigo_stamp;  /* faces: bit 0 is the first */
AMIGO_IMPORT(d3_view)    void d3_view(const float m[16]);    /* projection * eye */
AMIGO_IMPORT(d3_model)   void d3_model(const float m[16]);
AMIGO_IMPORT(d3_light)   void d3_light(int32_t i, float x, float y, float z, float reach, uint32_t rgb, float power); /* i: 0-15; reach 0: the sun */
AMIGO_IMPORT(d3_ambient) void d3_ambient(uint32_t sky, uint32_t ground);
AMIGO_IMPORT(d3_fog)     void d3_fog(uint32_t rgb, float near, float far);
AMIGO_IMPORT(d3_clear)   void d3_clear(void);                /* what comes next is in front */
/* triangles, three corners to each; bpp 0 is without a texture */
AMIGO_IMPORT(d3_tris)    void d3_tris(const void *px, int32_t bpp, int32_t w, int32_t h,
                                      const amigo_corner *corners, int32_t n, uint32_t tint, int32_t flags);
/* a mesh that stays the same for many frames: it is read again only when `version` changes (0:
   always). d3_image is what the meshes after it are cut out of, with a version too; bpp 0 is
   none. `places` is NULL for one copy as it is, or `count` of them. */
typedef struct { float x_axis[3], y_axis[3], z_axis[3], at[3]; uint32_t rgba; } amigo_place;
AMIGO_IMPORT(d3_image)   void d3_image(const void *px, int32_t bpp, int32_t w, int32_t h, uint32_t version);
AMIGO_IMPORT(d3_mesh)    void d3_mesh(const amigo_corner *corners, int32_t n, uint32_t version,
                                      const amigo_place *places, int32_t count, int32_t flags);
/* one convex shape at many places. A shape is 32-bit words: how many corners and faces, x y z
   of each corner (floats), then for each face how many corners it has and which. */
AMIGO_IMPORT(d3_shapes)  void d3_shapes(const void *shape, const amigo_stamp *stamps, int32_t n, int32_t flags);

/* input */
AMIGO_IMPORT(btn)           int32_t btn(int32_t i);
AMIGO_IMPORT(btnp)          int32_t btnp(int32_t i);
AMIGO_IMPORT(buttons)       int32_t buttons(void);
AMIGO_IMPORT(key)           int32_t key(int32_t k);
AMIGO_IMPORT(keyp)          int32_t keyp(int32_t k);
AMIGO_IMPORT(mouse_x)       int32_t mouse_x(void);
AMIGO_IMPORT(mouse_y)       int32_t mouse_y(void);
AMIGO_IMPORT(mouse_buttons) int32_t mouse_buttons(void);
AMIGO_IMPORT(mouse_wheel)   int32_t mouse_wheel(void);
AMIGO_IMPORT(mouse_pressed)  int32_t mouse_pressed(void);  /* buttons that went down this frame */
AMIGO_IMPORT(mouse_released) int32_t mouse_released(void); /* buttons that went up this frame */
AMIGO_IMPORT(mouse_inside)   int32_t mouse_inside(void);   /* pointer is over the screen */
AMIGO_IMPORT(cursor)         void cursor(int32_t show);    /* show/hide the host pointer */
AMIGO_IMPORT(mouse_grab)     void mouse_grab(int32_t on);  /* hold the pointer for mouse-look; Esc releases */
AMIGO_IMPORT(mouse_grabbed)  int32_t mouse_grabbed(void);
AMIGO_IMPORT(mouse_dx)       float mouse_dx(void);         /* motion this frame, host pixels */
AMIGO_IMPORT(mouse_dy)       float mouse_dy(void);

/* audio: eight channels (0-7), each a wavetable, noise or a sample, with an
   ADSR envelope and a resonant filter. Wavetables are 1-64 signed 8-bit
   samples. */
enum { AMIGO_FILTER_OFF, AMIGO_LOWPASS, AMIGO_HIGHPASS, AMIGO_BANDPASS, AMIGO_NOTCH };
AMIGO_IMPORT(snd_wave)   int32_t snd_wave(int32_t ch, const int8_t *samples, int32_t len);
AMIGO_IMPORT(snd_noise)  void snd_noise(int32_t ch, int32_t short_mode);
AMIGO_IMPORT(snd_freq)   void snd_freq(int32_t ch, float hz);
AMIGO_IMPORT(snd_vol)    void snd_vol(int32_t ch, float vol);
AMIGO_IMPORT(snd_pan)    void snd_pan(int32_t ch, float pan);
AMIGO_IMPORT(snd_env)    void snd_env(int32_t ch, float attack, float decay, float sustain, float release);
AMIGO_IMPORT(snd_filter) void snd_filter(int32_t ch, int32_t mode, float cutoff, float resonance);
AMIGO_IMPORT(snd_on)     void snd_on(int32_t ch);
AMIGO_IMPORT(snd_off)    void snd_off(int32_t ch);
AMIGO_IMPORT(snd_master) void snd_master(float vol);

/* notes and channels */
AMIGO_IMPORT(snd_on_for) void    snd_on_for(int32_t ch, float secs);          /* lets go by itself */
AMIGO_IMPORT(snd_glide)  void    snd_glide(int32_t ch, float secs);           /* pitch slides to a new snd_freq */
AMIGO_IMPORT(snd_shape)  void    snd_shape(int32_t ch, float shape);          /* -1 to 1: pulse width */
AMIGO_IMPORT(snd_dirt)   void    snd_dirt(int32_t ch, float drive, float crush); /* 0 to 1 */
AMIGO_IMPORT(snd_busy)   int32_t snd_busy(int32_t ch);                        /* still sounding? */
AMIGO_IMPORT(snd_meter)  float   snd_meter(int32_t ch);                       /* loudest last frame */
AMIGO_IMPORT(snd_reset)  void    snd_reset(int32_t ch);                       /* -1: all, and the echo */

/* samples: 64 slots sharing 512 KiB. A length of 0 empties a slot. With
   cycle = 1, snd_freq is samples per second; otherwise it is the pitch of a
   sound with that many samples to a cycle. */
enum { AMIGO_PCM_8BIT, AMIGO_PCM_4BIT };
enum { AMIGO_PCM_SMOOTH = 1, AMIGO_PCM_LOOP = 2, AMIGO_PCM_PINGPONG = 4, AMIGO_PCM_REVERSE = 8 };
AMIGO_IMPORT(snd_sample) int32_t snd_sample(int32_t slot, const void *data, int32_t len, int32_t format);
AMIGO_IMPORT(snd_pcm)    int32_t snd_pcm(int32_t ch, int32_t slot, float cycle, int32_t flags);
AMIGO_IMPORT(snd_loop)   void    snd_loop(int32_t ch, int32_t from, int32_t to);
AMIGO_IMPORT(snd_offset) void    snd_offset(int32_t ch, int32_t at);

/* modulators, and cords from them: snd_patch(ch, AMIGO_LFO_A, AMIGO_TO_PITCH,
   0.3f / 12) is a vibrato. Amount 0 pulls a cord out; a channel takes 8. */
enum { AMIGO_LFO_A, AMIGO_LFO_B, AMIGO_ENV, AMIGO_ENV2, AMIGO_SEQ, AMIGO_KNOB, AMIGO_PITCH, AMIGO_RAND, AMIGO_NOISE };
#define AMIGO_CHANNEL(ch)  (16 + (ch))              /* another channel's sound: FM, ring */
#define AMIGO_ENV_OF(ch)   (24 + (ch))              /* another channel's envelope: ducking */
#define AMIGO_TIMES(a, b)  ((a) | ((b) + 1) << 8)   /* one source times another */
enum {
    AMIGO_TO_PITCH, AMIGO_TO_PHASE, AMIGO_TO_SHAPE, AMIGO_TO_LEVEL, AMIGO_TO_RING, AMIGO_TO_PAN,
    AMIGO_TO_CUTOFF, AMIGO_TO_RESONANCE, AMIGO_TO_DRIVE, AMIGO_TO_CRUSH, AMIGO_TO_SEND, AMIGO_TO_LFO_A
};
enum { AMIGO_SINE, AMIGO_TRIANGLE, AMIGO_RISE, AMIGO_FALL, AMIGO_SQUARE, AMIGO_HOLD, AMIGO_DRIFT };
enum { AMIGO_SEQ_LOOP = 1, AMIGO_SEQ_PLUCK = 2, AMIGO_REST = -128 };
AMIGO_IMPORT(snd_patch)  int32_t snd_patch(int32_t ch, int32_t src, int32_t dst, float amount);
AMIGO_IMPORT(snd_lfo)    void    snd_lfo(int32_t ch, int32_t which, int32_t shape, float hz, float start);
AMIGO_IMPORT(snd_env2)   void    snd_env2(int32_t ch, float attack, float decay, float sustain, float release);
AMIGO_IMPORT(snd_seq)    int32_t snd_seq(int32_t ch, const int8_t *steps, int32_t len, float hz, int32_t flags);
AMIGO_IMPORT(snd_knob)   void    snd_knob(int32_t ch, float value);

/* one tape echo for every channel: seconds (to 1.3), feedback, Hz, then 0-1 */
AMIGO_IMPORT(snd_echo)   void    snd_echo(float time, float feedback, float tone, float wobble, float smear);
AMIGO_IMPORT(snd_send)   void    snd_send(int32_t ch, float amount);

#endif
