/* lumen.h — C bindings for Lumen carts.
 *
 * Build (clang):
 *   clang --target=wasm32 -O2 -nostdlib -Wl,--no-entry \
 *         -Wl,--export=init -Wl,--export=update -Wl,--export=draw \
 *         -Wl,--allow-undefined -o cart.wasm cart.c
 *
 * Colours are uint32_t: a palette index in indexed mode, 0xRRGGBBAA in RGBA mode.
 */
#ifndef LUMEN_H
#define LUMEN_H
#include <stdint.h>

#define LUMEN_IMPORT(name) __attribute__((import_module("lumen"), import_name(#name)))

enum { LUMEN_INDEXED = 0, LUMEN_RGBA = 1 };
enum { BTN_LEFT, BTN_RIGHT, BTN_UP, BTN_DOWN, BTN_A, BTN_B, BTN_X, BTN_Y, BTN_START, BTN_SELECT };
enum { FLIP_X = 1, FLIP_Y = 2, ROT_90 = 4 };
enum { BLEND_REPLACE, BLEND_ALPHA, BLEND_ADD, BLEND_MULTIPLY };
enum { FONT_8X8 = 0, FONT_MICRO = 1 };

/* system */
LUMEN_IMPORT(set_mode)   int32_t set_mode(int32_t w, int32_t h, int32_t mode);
LUMEN_IMPORT(width)      int32_t width(void);
LUMEN_IMPORT(height)     int32_t height(void);
LUMEN_IMPORT(color_mode) int32_t color_mode(void);
LUMEN_IMPORT(set_fps)    void    set_fps(int32_t fps);
LUMEN_IMPORT(time)       double  time(void);
LUMEN_IMPORT(frame)      int32_t frame(void);
LUMEN_IMPORT(random)     int32_t random(void);
LUMEN_IMPORT(quit)       void    quit(void);
LUMEN_IMPORT(trace)      void    trace(const char *s, int32_t len);
LUMEN_IMPORT(save)       int32_t save(const void *data, int32_t len);
LUMEN_IMPORT(load)       int32_t load(void *buf, int32_t cap);

/* draw state */
LUMEN_IMPORT(cls)           void cls(uint32_t c);
LUMEN_IMPORT(clip)          void clip(int32_t x, int32_t y, int32_t w, int32_t h);
LUMEN_IMPORT(noclip)        void noclip(void);
LUMEN_IMPORT(camera)        void camera(int32_t x, int32_t y);
LUMEN_IMPORT(pattern)       void pattern(uint32_t bits);
LUMEN_IMPORT(pattern_alt)   void pattern_alt(uint32_t bits, uint32_t alt);
LUMEN_IMPORT(blend)         void blend(int32_t mode);
LUMEN_IMPORT(pal)           void pal(uint32_t from, uint32_t to);
LUMEN_IMPORT(palt)          void palt(uint32_t c, int32_t transparent);
LUMEN_IMPORT(pal_reset)     void pal_reset(void);
LUMEN_IMPORT(palette_set)   void palette_set(uint32_t i, uint32_t rgb);
LUMEN_IMPORT(palette_get)   uint32_t palette_get(uint32_t i);
LUMEN_IMPORT(palette_reset) void palette_reset(void);
LUMEN_IMPORT(palette_load)  void palette_load(const uint32_t *rgb, int32_t count);
LUMEN_IMPORT(font)          void font(int32_t id, int32_t scale);

/* primitives */
LUMEN_IMPORT(pset)        void pset(int32_t x, int32_t y, uint32_t c);
LUMEN_IMPORT(points)      void points(const int32_t *xyc, int32_t n); /* n of {x, y, colour} */
LUMEN_IMPORT(pget)        uint32_t pget(int32_t x, int32_t y);
LUMEN_IMPORT(line)        void line(int32_t x0, int32_t y0, int32_t x1, int32_t y1, uint32_t c);
LUMEN_IMPORT(rect)        void rect(int32_t x, int32_t y, int32_t w, int32_t h, uint32_t c);
LUMEN_IMPORT(rectfill)    void rectfill(int32_t x, int32_t y, int32_t w, int32_t h, uint32_t c);
LUMEN_IMPORT(rrect)       void rrect(int32_t x, int32_t y, int32_t w, int32_t h, int32_t r, uint32_t c);
LUMEN_IMPORT(rrectfill)   void rrectfill(int32_t x, int32_t y, int32_t w, int32_t h, int32_t r, uint32_t c);
LUMEN_IMPORT(circ)        void circ(int32_t x, int32_t y, int32_t r, uint32_t c);
LUMEN_IMPORT(circfill)    void circfill(int32_t x, int32_t y, int32_t r, uint32_t c);
LUMEN_IMPORT(ellipse)     void ellipse(int32_t x, int32_t y, int32_t rx, int32_t ry, uint32_t c);
LUMEN_IMPORT(ellipsefill) void ellipsefill(int32_t x, int32_t y, int32_t rx, int32_t ry, uint32_t c);
LUMEN_IMPORT(tri)         void tri(int32_t x0, int32_t y0, int32_t x1, int32_t y1, int32_t x2, int32_t y2, uint32_t c);
LUMEN_IMPORT(trifill)     void trifill(int32_t x0, int32_t y0, int32_t x1, int32_t y1, int32_t x2, int32_t y2, uint32_t c);
LUMEN_IMPORT(poly)        void poly(const int32_t *xy, int32_t n, uint32_t c);
LUMEN_IMPORT(polyfill)    void polyfill(const int32_t *xy, int32_t n, uint32_t c);
LUMEN_IMPORT(gradient)    void gradient(int32_t x, int32_t y, int32_t w, int32_t h, uint32_t c0, uint32_t c1, int32_t vertical);

/* text */
LUMEN_IMPORT(text)       int32_t text(const char *s, int32_t len, int32_t x, int32_t y, uint32_t c);
LUMEN_IMPORT(text_width) int32_t text_width(const char *s, int32_t len);

/* images: bpp is 1, 2, 4, 8 (palette indices, packed MSB-first) or 32 (R,G,B,A bytes) */
LUMEN_IMPORT(blit)     void blit(const void *px, int32_t bpp, int32_t w, int32_t h, int32_t x, int32_t y, int32_t flags);
LUMEN_IMPORT(blit_ex)  void blit_ex(const void *px, int32_t bpp, int32_t stride,
                                    int32_t sx, int32_t sy, int32_t sw, int32_t sh,
                                    int32_t dx, int32_t dy, int32_t dw, int32_t dh, int32_t flags);
/* textured shapes: `m` is an affine matrix {a, b, c, d, tx, ty} (x' = a*x + c*y + tx,
   y' = b*x + d*y + ty); `tint` is 0xRRGGBBAA multiplied into the texture.
   flags: LUMEN_FLIP_X, LUMEN_FLIP_Y, plus these two. */
enum { LUMEN_TEX_LINEAR = 8, LUMEN_TEX_REPEAT = 16 };
LUMEN_IMPORT(blit_xf)  void blit_xf(const void *px, int32_t bpp, int32_t stride,
                                    int32_t sx, int32_t sy, int32_t sw, int32_t sh,
                                    const float m[6], uint32_t tint, int32_t flags);
LUMEN_IMPORT(tex_poly) void tex_poly(const void *px, int32_t bpp, int32_t w, int32_t h,
                                     const float *uv, int32_t n, const float m[6], uint32_t tint, int32_t flags);
LUMEN_IMPORT(tex_tris) void tex_tris(const void *px, int32_t bpp, int32_t w, int32_t h,
                                     const float *xyuv, int32_t n, uint32_t tint, int32_t flags);
LUMEN_IMPORT(sheet)    void sheet(const void *px, int32_t bpp, int32_t w, int32_t h, int32_t cw, int32_t ch);
LUMEN_IMPORT(spr)      void spr(int32_t n, int32_t x, int32_t y, int32_t flags);
LUMEN_IMPORT(spr_ex)   void spr_ex(int32_t n, int32_t x, int32_t y, int32_t cw, int32_t ch, int32_t scale, int32_t flags);
LUMEN_IMPORT(map)      void map(const uint8_t *tiles, int32_t map_w, int32_t mx, int32_t my, int32_t mw, int32_t mh,
                                int32_t dx, int32_t dy, int32_t empty);
/* light maps: spreads the light each cell of a w by h grid gives off (r, g, b floats; 1 is
   full) to its neighbours, times each cell's own `fade` per step, and writes RGBA pixels on
   top of `ambient` (0xRRGGBB). Stretch them over the screen with blit_xf, LUMEN_TEX_LINEAR
   and multiply blending. */
LUMEN_IMPORT(lightmap) void lightmap(const float *rgb, const float *fade, uint32_t *out, int32_t w, int32_t h, uint32_t ambient);
LUMEN_IMPORT(fb_write) void fb_write(const void *buf);
LUMEN_IMPORT(fb_read)  void fb_read(void *buf);

/* input */
LUMEN_IMPORT(btn)           int32_t btn(int32_t i);
LUMEN_IMPORT(btnp)          int32_t btnp(int32_t i);
LUMEN_IMPORT(buttons)       int32_t buttons(void);
LUMEN_IMPORT(key)           int32_t key(int32_t k);
LUMEN_IMPORT(keyp)          int32_t keyp(int32_t k);
LUMEN_IMPORT(mouse_x)       int32_t mouse_x(void);
LUMEN_IMPORT(mouse_y)       int32_t mouse_y(void);
LUMEN_IMPORT(mouse_buttons) int32_t mouse_buttons(void);
LUMEN_IMPORT(mouse_wheel)   int32_t mouse_wheel(void);
LUMEN_IMPORT(mouse_pressed)  int32_t mouse_pressed(void);  /* buttons that went down this frame */
LUMEN_IMPORT(mouse_released) int32_t mouse_released(void); /* buttons that went up this frame */
LUMEN_IMPORT(mouse_inside)   int32_t mouse_inside(void);   /* pointer is over the screen */
LUMEN_IMPORT(cursor)         void cursor(int32_t show);    /* show/hide the host pointer */
LUMEN_IMPORT(mouse_grab)     void mouse_grab(int32_t on);  /* hold the pointer for mouse-look; Esc releases */
LUMEN_IMPORT(mouse_grabbed)  int32_t mouse_grabbed(void);
LUMEN_IMPORT(mouse_dx)       float mouse_dx(void);         /* motion this frame, host pixels */
LUMEN_IMPORT(mouse_dy)       float mouse_dy(void);

/* audio: eight channels (0-7), each a wavetable, noise or a sample, with an
   ADSR envelope and a resonant filter. Wavetables are 1-64 signed 8-bit
   samples. */
enum { LUMEN_FILTER_OFF, LUMEN_LOWPASS, LUMEN_HIGHPASS, LUMEN_BANDPASS, LUMEN_NOTCH };
LUMEN_IMPORT(snd_wave)   int32_t snd_wave(int32_t ch, const int8_t *samples, int32_t len);
LUMEN_IMPORT(snd_noise)  void snd_noise(int32_t ch, int32_t short_mode);
LUMEN_IMPORT(snd_freq)   void snd_freq(int32_t ch, float hz);
LUMEN_IMPORT(snd_vol)    void snd_vol(int32_t ch, float vol);
LUMEN_IMPORT(snd_pan)    void snd_pan(int32_t ch, float pan);
LUMEN_IMPORT(snd_env)    void snd_env(int32_t ch, float attack, float decay, float sustain, float release);
LUMEN_IMPORT(snd_filter) void snd_filter(int32_t ch, int32_t mode, float cutoff, float resonance);
LUMEN_IMPORT(snd_on)     void snd_on(int32_t ch);
LUMEN_IMPORT(snd_off)    void snd_off(int32_t ch);
LUMEN_IMPORT(snd_master) void snd_master(float vol);

/* notes and channels */
LUMEN_IMPORT(snd_on_for) void    snd_on_for(int32_t ch, float secs);          /* lets go by itself */
LUMEN_IMPORT(snd_glide)  void    snd_glide(int32_t ch, float secs);           /* pitch slides to a new snd_freq */
LUMEN_IMPORT(snd_shape)  void    snd_shape(int32_t ch, float shape);          /* -1 to 1: pulse width */
LUMEN_IMPORT(snd_dirt)   void    snd_dirt(int32_t ch, float drive, float crush); /* 0 to 1 */
LUMEN_IMPORT(snd_busy)   int32_t snd_busy(int32_t ch);                        /* still sounding? */
LUMEN_IMPORT(snd_meter)  float   snd_meter(int32_t ch);                       /* loudest last frame */
LUMEN_IMPORT(snd_reset)  void    snd_reset(int32_t ch);                       /* -1: all, and the echo */

/* samples: 64 slots sharing 512 KiB. A length of 0 empties a slot. With
   cycle = 1, snd_freq is samples per second; otherwise it is the pitch of a
   sound with that many samples to a cycle. */
enum { LUMEN_PCM_8BIT, LUMEN_PCM_4BIT };
enum { LUMEN_PCM_SMOOTH = 1, LUMEN_PCM_LOOP = 2, LUMEN_PCM_PINGPONG = 4, LUMEN_PCM_REVERSE = 8 };
LUMEN_IMPORT(snd_sample) int32_t snd_sample(int32_t slot, const void *data, int32_t len, int32_t format);
LUMEN_IMPORT(snd_pcm)    int32_t snd_pcm(int32_t ch, int32_t slot, float cycle, int32_t flags);
LUMEN_IMPORT(snd_loop)   void    snd_loop(int32_t ch, int32_t from, int32_t to);
LUMEN_IMPORT(snd_offset) void    snd_offset(int32_t ch, int32_t at);

/* modulators, and cords from them: snd_patch(ch, LUMEN_LFO_A, LUMEN_TO_PITCH,
   0.3f / 12) is a vibrato. Amount 0 pulls a cord out; a channel takes 8. */
enum { LUMEN_LFO_A, LUMEN_LFO_B, LUMEN_ENV, LUMEN_ENV2, LUMEN_SEQ, LUMEN_KNOB, LUMEN_PITCH, LUMEN_RAND, LUMEN_NOISE };
#define LUMEN_CHANNEL(ch)  (16 + (ch))              /* another channel's sound: FM, ring */
#define LUMEN_ENV_OF(ch)   (24 + (ch))              /* another channel's envelope: ducking */
#define LUMEN_TIMES(a, b)  ((a) | ((b) + 1) << 8)   /* one source times another */
enum {
    LUMEN_TO_PITCH, LUMEN_TO_PHASE, LUMEN_TO_SHAPE, LUMEN_TO_LEVEL, LUMEN_TO_RING, LUMEN_TO_PAN,
    LUMEN_TO_CUTOFF, LUMEN_TO_RESONANCE, LUMEN_TO_DRIVE, LUMEN_TO_CRUSH, LUMEN_TO_SEND, LUMEN_TO_LFO_A
};
enum { LUMEN_SINE, LUMEN_TRIANGLE, LUMEN_RISE, LUMEN_FALL, LUMEN_SQUARE, LUMEN_HOLD, LUMEN_DRIFT };
enum { LUMEN_SEQ_LOOP = 1, LUMEN_SEQ_PLUCK = 2, LUMEN_REST = -128 };
LUMEN_IMPORT(snd_patch)  int32_t snd_patch(int32_t ch, int32_t src, int32_t dst, float amount);
LUMEN_IMPORT(snd_lfo)    void    snd_lfo(int32_t ch, int32_t which, int32_t shape, float hz, float start);
LUMEN_IMPORT(snd_env2)   void    snd_env2(int32_t ch, float attack, float decay, float sustain, float release);
LUMEN_IMPORT(snd_seq)    int32_t snd_seq(int32_t ch, const int8_t *steps, int32_t len, float hz, int32_t flags);
LUMEN_IMPORT(snd_knob)   void    snd_knob(int32_t ch, float value);

/* one tape echo for every channel: seconds (to 1.3), feedback, Hz, then 0-1 */
LUMEN_IMPORT(snd_echo)   void    snd_echo(float time, float feedback, float tone, float wobble, float smear);
LUMEN_IMPORT(snd_send)   void    snd_send(int32_t ch, float amount);

#endif
