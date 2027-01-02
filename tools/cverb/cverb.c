/* Twelve Rack T14 Shoreline. Every row describes a synthetic space.
   The four loop gains are 0.001^(delay / (sample_rate * 0.25 * decay)).
   Keep the original tap positions in quarter-rate samples at both rates. */
#include "cverb.h"
#include <string.h>

typedef struct {
    const char *name;
    float gain48[4], gain44[4], damping, late;
    unsigned lag[12];
    float tap[12];
} Preset;

static const Preset presets[CV_VOICES] = {
    { "Room", /* 0.75 s */
      {0.784031153f, 0.735077858f, 0.67972517f, 0.642194629f},
      {0.767341435f, 0.715339959f, 0.656909704f, 0.617529333f},
      0.270000011f, 0.449999988f,
      {0, 17, 24, 34, 39, 69, 110, 150, 175, 279, 309, 369},
      {0.600000024f, 0.340000004f, -0.25f, 0.25f, 0.119999997f, -0.200000003f,
       0.270000011f, -0.200000003f, 0.109999999f, -0.100000001f, 0.0700000003f, 0.0599999987f} },
    { "Plate", /* 2.25 s */
      {0.922099471f, 0.902494252f, 0.879247427f, 0.862757802f},
      {0.915509582f, 0.894343078f, 0.869297743f, 0.851567745f},
      0.0549999997f, 0.819999993f,
      {0, 3, 8, 14, 21, 29, 40, 51, 62, 82, 95, 112},
      {0.389999986f, -0.319999993f, 0.310000002f, 0.280000001f, -0.270000011f, 0.25f,
       -0.209999993f, 0.200000003f, -0.180000007f, -0.159999996f, 0.119999997f, 0.0900000036f} },
    { "Hall", /* 3.1 s */
      {0.942834556f, 0.928242147f, 0.910826147f, 0.898395836f},
      {0.937939167f, 0.922149658f, 0.903333545f, 0.889923453f},
      0.230000004f, 0.720000029f,
      {0, 43, 73, 132, 178, 234, 287, 380, 434, 489, 673, 811},
      {0.449999988f, 0.370000005f, -0.209999993f, 0.289999992f, 0.129999995f, -0.25f,
       0.159999996f, 0.219999999f, -0.189999998f, 0.150000006f, -0.0799999982f, 0.0599999987f} },
    { "Cave", /* 4.5 s */
      {0.960260093f, 0.949996948f, 0.937681973f, 0.928847551f},
      {0.956822634f, 0.945697129f, 0.932361364f, 0.922804296f},
      0.319999993f, 0.649999976f,
      {0, 50, 69, 102, 116, 205, 330, 449, 525, 837, 925, 1107},
      {0.600000024f, 0.340000004f, -0.25f, 0.25f, 0.119999997f, -0.200000003f,
       0.270000011f, -0.200000003f, 0.109999999f, -0.100000001f, 0.0700000003f, 0.0599999987f} },
    { "Studio 111", /* 3.24 s */
      {0.945235729f, 0.931233585f, 0.914509594f, 0.902564824f},
      {0.94053942f, 0.92538476f, 0.907310486f, 0.894419193f},
      0.0780000016f, 0.925000012f,
      {191, 271, 315, 358, 390, 426, 457, 516, 625, 778, 914, 1221},
      {0.0520000011f, -0.136999995f, 0.202000007f, -0.264999986f, 0.294f, -0.32100001f,
       0.25999999f, 0.226999998f, -0.184f, 0.134000003f, -0.108999997f, 0.0790000036f} },
    { "Bright", /* 2.1 s */
      {0.9167732f, 0.895904899f, 0.87120235f, 0.853708327f},
      {0.90975517f, 0.887238085f, 0.860643804f, 0.841850281f},
      0.0350000001f, 0.839999974f,
      {36, 60, 92, 122, 149, 192, 244, 282, 340, 391, 462, 521},
      {0.121398836f, -0.150303319f, 0.179207817f, 0.202331394f, -0.237016782f, 0.219674096f,
       -0.225454986f, 0.254359484f, 0.237016782f, -0.289044857f, 0.208112299f, -0.184988707f} },
    { "Dark", /* 1.8 s */
      {0.903591692f, 0.879641175f, 0.85141027f, 0.831497788f},
      {0.895526826f, 0.869721472f, 0.839384019f, 0.818039f},
      0.360000014f, 0.769999981f,
      {12, 31, 61, 89, 131, 158, 191, 223, 260, 302, 372, 432},
      {0.19348833f, 0.151162758f, -0.169302285f, 0.199534848f, -0.217674375f, 0.296279013f,
       0.350697577f, -0.235813901f, 0.181395322f, -0.187441826f, -0.133023232f, 0.139069736f} },
    { "Silo", /* 4.65 s */
      {0.961517036f, 0.951570272f, 0.93963027f, 0.931061745f},
      {0.958185911f, 0.947401941f, 0.934470117f, 0.925198853f},
      0.104999997f, 0.850000024f,
      {204, 276, 334, 440, 566, 629, 775, 887, 991, 1118, 1207, 1310},
      {0.128364012f, 0.103913724f, -0.146701723f, 0.183377162f, -0.16503945f, 0.189489737f,
       0.2200526f, -0.256728023f, 0.287290871f, 0.311741173f, -0.238390297f, 0.226165161f} },
    { "Surf", /* 2.84 s */
      {0.937767267f, 0.921935856f, 0.903070867f, 0.889626563f},
      {0.932453752f, 0.915332735f, 0.894965053f, 0.88047272f},
      0.0610000007f, 0.75999999f,
      {169, 197, 242, 299, 349, 426, 508, 589, 726, 847, 1012, 1184},
      {0.474720031f, -0.322809637f, 0.24685441f, -0.170899212f, 0.0759552047f, -0.0949440077f,
       -0.227865607f, 0.147163212f, -0.132921606f, 0.113932803f, 0.0712080076f, -0.0617136024f} },
    { "Cloud", /* 12.6 s */
      {0.98562181f, 0.981846631f, 0.977281868f, 0.973983467f},
      {0.984360278f, 0.980257154f, 0.975297809f, 0.97171551f},
      0.075000003f, 0.995000005f,
      {401, 479, 572, 661, 766, 895, 1006, 1137, 1258, 1367, 1425, 1513},
      {0.0120000001f, -0.0219999999f, 0.0370000005f, 0.0560000017f, -0.0790000036f, 0.105999999f,
       -0.144999996f, 0.179000005f, 0.202000007f, -0.224999994f, 0.246000007f, -0.234999999f} },
};

static void stream_tick(CVerbStream *s, const float *x, float *out) {
    unsigned i, k, p = s->pos;
    for (i = 0; i < 4; i++) {
        float z = 0;
        s->history[p] = x[i];
        for (k = 0; k < 12; k++) {
            unsigned n = p-s->lag[k];
            if (n >= 1792) n += 1792;
            z += s->history[n]*s->tap[k];
        }
        out[i] = z;
        if (++p == 1792) p = 0;
    }
    s->pos = p;
}

static float leg(CVerbHall *s, unsigned k, unsigned base, unsigned len, float *v) {
    float x;
    unsigned idx = s->pos[k];
    x = s->delay[base+idx];
    s->damp[k] = x+s->hf*(s->damp[k]-x);
    *v = s->gain[k]*s->damp[k];
    s->pos[k] = idx+1 == len?0:idx+1;
    return x;
}

static void hall_tick(CVerbHall *s, const float *in, float *l, float *r, float *drip) {
    unsigned i;
    float e[4];
    stream_tick(&s->room, in, e);
    for (i = 0; i < 4; i++) {
        unsigned a = s->pos[0], b = s->pos[1]+317, c = s->pos[2]+718, d = s->pos[3]+1221;
        float u, v, w, z;
        float x0 = leg(s, 0, 0, 317, &u);
        float x1 = leg(s, 1, 317, 401, &v);
        float x2 = leg(s, 2, 718, 503, &w);
        float x3 = leg(s, 3, 1221, 577, &z);
        float t = e[i]*.25f;
        /* Normalized Hadamard feedback. Damping and gain are per leg. */
        s->delay[a] = t+.5f*(u+v+w+z);
        s->delay[b] = t+.5f*(u-v+w-z);
        s->delay[c] = -t+.5f*(u+v-w-z);
        s->delay[d] = t+.5f*(u-v-w+z);
        /* Reduce only the direct spring splash. The four delay lines still
     receive the original excitation. State 92 follows Surf's last allpass. */
        if (drip) {
            *drip += .62f*(e[i]-*drip);
            e[i] = .55f*(*drip);
        }
        l[i] = .5f*e[i]+.5f*s->late*(x0+x1-x2-x3);
        r[i] = .5f*e[i]+.5f*s->late*(x0-x1+x2-x3);
    }
}

/* Two parallel allpass branches per stage. States live at the start of
   the old delay arrays so reset, coefficient and panel layouts stay valid. */
static inline float ap1(float *mem, float x, float a) {
    float y = *mem+a*x;
    *mem = x-a*y;
    return y;
}

static inline float even48(float *m, float x) {
    return ap1(m+1, ap1(m, x, 0.38448876f), 0.04064429f);
}

static inline float odd48(float *m, float x) {
    return ap1(m+3, ap1(m+2, x, 0.16483664f), 0.73989948f);
}

static inline float even24(float *m, float x) {
    return ap1(m+2, ap1(m+1, ap1(m, x, 0.03723373f), 0.29266767f), 0.66585671f);
}

static inline float odd24(float *m, float x) {
    return ap1(m+5, ap1(m+4, ap1(m+3, x, 0.14113856f), 0.47150192f), 0.87931057f);
}

static void down(CVerbSend *restrict s,
                 const float *restrict in, float *restrict quarter) {
    unsigned i;
    float mid[8];
    for (i = 0; i < 8; i++)
        mid[i] = .5f*(even48(s->x, in[i*2+1])+odd48(s->x, in[i*2]));
    for (i = 0; i < 4; i++)
        quarter[i] = .5f*(even24(s->mid, mid[i*2+1])+odd24(s->mid, mid[i*2]));
}

static void up(CVerbReturn *restrict s,
               const float *restrict quarter, float *restrict out) {
    unsigned i;
    float mid[8];
    for (i = 0; i < 4; i++) {
        mid[2*i] = even24(s->x, quarter[i]);
        mid[2*i+1] = odd24(s->x, quarter[i]);
    }
    for (i = 0; i < 8; i++) {
        out[2*i] = even48(s->mid, mid[i]);
        out[2*i+1] = odd48(s->mid, mid[i]);
    }
}

/* Wet send only. Short dispersion stages followed by fixed, unequal
   delays. Retain the outgoing early splash filter at mid[92]. */
static void surf(CVerbSend *s, float *x) {
    unsigned i, k;
    float *z = s->mid+10;
    unsigned pos = s->idx[0];
    for (i = 0; i < 4; i++) {
        float a = x[i], b, c, d;
        z[0] += .083f*(a-z[0]);
        a -= z[0];
        z[1] += .22f*(a-z[1]);
        a += .32f*(a-z[1]);
        for (k = 2; k < 6; k++) a = ap1(z+k, a, .29f);
        b = z[14+(pos&7)];
        z[14+(pos&7)] = a;
        for (; k < 10; k++) a = ap1(z+k, a, .45f);
        c = z[22+(pos&15)];
        z[22+(pos&15)] = a;
        for (; k < 14; k++) a = ap1(z+k, a, .59f);
        d = z[38+(pos&31)];
        z[38+(pos&31)] = a;
        pos = (pos+1)&31;
        x[i] = .37f*b-.51f*c+.46f*d;
    }
    s->idx[0] = pos;
}

/* First 6 slots of each bank are reserved for the resamplers.
   Three unequal allpasses diffuse an attack without changing the dry return.
   All state belongs to the existing bounded reset. */
static inline float scatter(float *buf, unsigned n, unsigned *counter, float a, float x) {
    unsigned k = *counter;
    float y = buf[k]-a*x;
    buf[k] = x+a*y;
    *counter = (k+1u == n?0u:k+1u);
    return y;
}

static void cloud(CVerbWet *s, float *q) {
    unsigned j;
    unsigned *meta = s->send.idx;
    for (j = 0; j < 4; j++) {
        float x = q[j];
        s->send.hp += .052f*(x-s->send.hp);
        x -= s->send.hp;
        x = scatter(s->send.x+8, 23, meta, .61f, x);
        x = scatter(s->left.x+8, 37, meta+1, -.56f, x);
        x = scatter(s->send.mid+8, 79, meta+2, .66f, x);
        q[j] = x;
    }
}

static void wet_tick(CVerbWet *restrict s, const float *restrict in,
              float *restrict left, float *restrict right) {
    float q[4], l[4], r[4];
    down(&s->send, in, q);
    if (s->send.flavor == 9.f) surf(&s->send, q);
    else if (s->send.flavor == 10.f) cloud(s, q);
    hall_tick(&s->hall, q, l, r, s->send.flavor == 9.f ? s->send.mid + 92 : NULL);
    up(&s->left, l, left);
    up(&s->right, r, right);
}

/* Isolated inner insert. The stock wrapper handles bypass. Input planes may
   coincide. Output planes must be different. Both can alias the input pair.
   Mix target in [0, 1]. Return 1 without touching outputs if not selected.
   Dispatch must use original worker outside an owned active generation. */
static int insert16(CVerbInstance *s, const float *const *in, float *const *out, const float *target) {
    float x[16], l[16], r[16], m, d, t;
    unsigned i;
    if (!s || s->ready != 1 || !target) return 1;
    t = *target;
    if (!(t >= 0 && t <= 1)) return 1;
    m = s->mix;
    d = (t-m) * .00390625f;
    for (i = 0; i < 16; i++) x[i] = .5f*(in[0][i]+in[1][i]);
    wet_tick(&s->wet, x, l, r);
    for (i = 0; i < 16; i++) {
        float u = in[0][i], v = in[1][i], a, b;
        m += d;
        a = (1.f-m) * u + m * l[i];
        b = (1.f-m) * v + m * r[i];
        if (a > 1.f) a = 1.f;
        if (b > 1.f) b = 1.f;
        if (a < -1.f) a = -1.f;
        if (b < -1.f) b = -1.f;
        out[0][i] = a;
        out[1][i] = b;
    }
    s->mix = m;
    return 0;
}

static void configure(CVerb *s, unsigned kind, unsigned rate, unsigned pd, unsigned decay, unsigned tone, unsigned color) {
    unsigned i;
    const Preset *x = &presets[kind-1];
    CVerbHall *h = &s->fx.wet.hall;
    const float *gain = rate == 48000u ? x->gain48 : x->gain44;
    /* Shorter early-reflection spacing for room. At most 1513+254 samples. */
    for (i = 0; i < 12; i++) {
        unsigned lag = x->lag[i];
        h->room.tap[i] = x->tap[i];
        h->room.lag[i] = lag+pd*2u;
    }
    for (i = 0; i < 4; i++) {
        float g = gain[i], loss = 1.f-g;
        h->gain[i] = 1.f-loss*(1.f+(64.f-(float)(int) decay) * .0078125f);
    }
    h->hf = x->damping*(1.f+(64.f-(float)(int) tone) * .0078125f);
    h->late = x->late;
    /* Color changes never restart the tank. Keep all gains below unity. */
    if (color == CV_WARM) {
        h->hf += .12f*(1.f-h->hf);
    } else if (color == CV_VINTAGE) {
        h->hf += .32f*(1.f-h->hf);
        h->late *= .88f;
    } else if (color == CV_LUSH) {
        for (i = 0; i < 4; i++) h->gain[i] += .18f*(1.f-h->gain[i]);
        h->late += .22f*(1.f-h->late);
    } else if (color == CV_AIR) {
        h->hf *= .38f;
    }
    /* Studio 111 and Cloud share the same diffusion stage. */
    s->fx.wet.send.flavor = kind == CV_SURF ? 9.f :
                            (kind == CV_STUDIO_111 || kind == CV_CLOUD) ? 10.f : 0.f;
    s->last_pd = pd | (color << 8);
    s->last_d = decay;
    s->last_t = tone;
    s->valid = 1;
}

const char *cverb_name(unsigned voice) {
    return voice && voice <= CV_VOICES ? presets[voice-1].name : NULL;
}

void cverb_reset(CVerb *s) {
    if (!s) return;
    s->voice = 0;
    s->rate = 0;
    s->cleared = 0;
    s->valid = 0;
}

int cverb_process(CVerb *s, unsigned rate, const CVerbParams *p,
                  const float *const in[2], float *const out[2]) {
    if (!s || !p || !in || !out || !in[0] || !in[1] || !out[0] || !out[1] ||
        out[0] == out[1] || (rate != 48000 && rate != 44100) ||
        !p->voice || p->voice > CV_VOICES || p->character > CV_AIR ||
        p->pre_delay > 127 || p->decay > 127 || p->tone > 127 || p->mix > 127) {
        cverb_reset(s);
        return 1;
    }
    if (s->voice != p->voice || s->rate != rate) {
        cverb_reset(s);
        s->voice = p->voice;
        s->rate = rate;
    }

    /* Bound work on a room switch. Clear one 512-byte slice per dry block. */
    if (s->cleared < sizeof(s->fx)) {
        unsigned n = sizeof(s->fx) - s->cleared;
        if (n > 512) n = 512;
        memset((unsigned char *)&s->fx + s->cleared, 0, n);
        s->cleared += n;
        if (s->cleared == sizeof(s->fx)) s->fx.ready = 1;
        for (unsigned i = 0; i < CV_BLOCK; ++i) {
            float a = in[0][i], b = in[1][i];
            out[0][i] = a;
            out[1][i] = b;
        }
        return 0;
    }

    unsigned key = p->pre_delay | (p->character << 8);
    if (!s->valid || s->last_pd != key || s->last_d != p->decay || s->last_t != p->tone)
        configure(s, p->voice, rate, p->pre_delay, p->decay, p->tone, p->character);

    float mix = (float)p->mix * (1.f / 127.f);
    if (s->fx.mix < .00001f && mix == 0.f) s->fx.mix = 0.f;
    if (s->fx.mix > .99999f && mix == 1.f) s->fx.mix = 1.f;
    return insert16(&s->fx, in, out, &mix);
}
