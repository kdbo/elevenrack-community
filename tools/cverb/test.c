#include "shoreline.h"
#include <assert.h>
#include <math.h>
#include <stdio.h>
#include <string.h>

#ifdef NDEBUG
#error Run tests with assertions enabled
#endif

static CVerb insert;
static float l[CV_BLOCK], r[CV_BLOCK], a[CV_BLOCK], b[CV_BLOCK];
static const float *const in[] = {l, r};
static float *const out[] = {a, b};

static void render(unsigned rate, CVerbParams *p) {
    assert(cverb_process(&insert, rate, p, in, out) == 0);
    for (unsigned i = 0; i < CV_BLOCK; ++i) {
        assert(isfinite(a[i]) && fabsf(a[i]) <= 1.f);
        assert(isfinite(b[i]) && fabsf(b[i]) <= 1.f);
    }
}

static double impulse(unsigned rate, CVerbParams *p) {
    cverb_reset(&insert);
    l[0] = .125f;
    r[0] = -.25f;
    for (unsigned j = 0; j < 32; ++j) {
        render(rate, p);
        assert(!memcmp(a, l, sizeof l) && !memcmp(b, r, sizeof r));
    }
    l[0] = r[0] = 0.f;
    /* Warm up Mix and prove the previous tail is gone. */
    for (unsigned j = 0; j < 512; ++j) {
        render(rate, p);
        for (unsigned i = 0; i < CV_BLOCK; ++i) assert(!a[i] && !b[i]);
    }
    assert(insert.fx.mix == 1.f);
    l[0] = r[0] = .5f;
    double energy = 0, stereo = 0;
    for (unsigned j = 0; j < 1536; ++j) {
        render(rate, p);
        l[0] = r[0] = 0.f;
        for (unsigned i = 0; i < CV_BLOCK; ++i) {
            energy += a[i]*a[i] + b[i]*b[i];
            stereo += fabsf(a[i] - b[i]);
        }
    }
    assert(energy > 1e-9 && stereo > 1e-6);
    return energy;
}

static void test_adapter(void) {
    CVerbParams p = {0}, q = {0};
    uint32_t word;
    for (unsigned k = 0; k < 128; ++k) {
        p.voice = shoreline_voice(k);
        assert(p.voice == (k * 11) / 128);
        for (p.character = 0; p.character <= CV_AIR; ++p.character) {
            for (p.pre_delay = 0; p.pre_delay < 128; ++p.pre_delay) {
                assert(shoreline_encode(&p, &word));
                assert(shoreline_dial(word) == p.pre_delay);
                assert(shoreline_decode(word, &q) == (p.voice != CV_STOCK));
                if (p.voice) {
                    assert(p.voice == q.voice && p.character == q.character &&
                           p.pre_delay == q.pre_delay);
                }
                assert(!shoreline_decode(word | 1u, &q));
            }
        }
    }
    assert(!shoreline_decode(0x00140b00u, &q)); /* bad voice */
    assert(!shoreline_decode(0x00145100u, &q)); /* bad character */
}

int main(void) {
    test_adapter();
    assert(!cverb_name(CV_STOCK) && !cverb_name(CV_VOICES+1));
    CVerbParams p = {0, CV_OFF, 0, 64, 64, 127};
    a[0] = .375f;
    assert(cverb_process(&insert, 48000, &p, in, out) == 1 && a[0] == .375f);
    p.voice = CV_HALL;
    assert(cverb_process(&insert, 96000, &p, in, out) == 1);
    p.mix = 128;
    assert(cverb_process(&insert, 48000, &p, in, out) == 1);
    p.mix = 127;

    for (unsigned rate = 44100; rate <= 48000; rate += 3900) {
        for (p.voice = CV_ROOM; p.voice <= CV_VOICES; ++p.voice) {
            double neutral = 0;
            for (p.character = CV_OFF; p.character <= CV_AIR; ++p.character) {
                p.pre_delay = p.voice == CV_CLOUD ? 127 : 0;
                double energy = impulse(rate, &p);
                if (p.character == CV_OFF) neutral = energy;
                else assert(fabs(energy - neutral) > 1e-10);
            }
        }
    }

    p = (CVerbParams){CV_PLATE, CV_AIR, 127, 0, 127, 0};
    l[2] = .125f;
    r[7] = -.25f;
    float *const inplace[] = {l, r};
    for (unsigned i = 0; i < 64; ++i) {
        assert(!cverb_process(&insert, 48000, &p, in, inplace));
        assert(l[2] == .125f && r[7] == -.25f);
    }
    p.decay = 127;
    p.tone = 0;
    p.character = CV_LUSH;
    p.mix = 127;
    render(48000, &p);
    assert(insert.fx.mix > 0 && insert.fx.mix < 1);
    p.voice = CV_SURF;
    render(48000, &p);
    assert(insert.cleared == 512);
    render(44100, &p);
    assert(insert.cleared == 512);
    printf("Passed 10 voices x 5 characters x 2 rates, resets, ramps and in-place dry. State %u bytes.\n",
           (unsigned)sizeof(CVerb));
    return 0;
}
