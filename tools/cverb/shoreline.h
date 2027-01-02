/* Optional T14 Shoreline rig adapter. Only for the Eleven SR Pre-Delay word. */
#ifndef CVERB_SHORELINE_H
#define CVERB_SHORELINE_H
#include "cverb.h"

static inline unsigned shoreline_voice(unsigned knob6) {
    return knob6 < 128u ? (knob6 * 11u) >> 7 : CV_STOCK;
}

static inline unsigned shoreline_dial(uint32_t word) {
    return (word >> 25) ^ 64u;
}

/* Zero means ordinary SR or an unknown layout. Leave that rig untouched. */
static inline int shoreline_decode(uint32_t word, CVerbParams *p) {
    unsigned v = (word >> 8) & 15u;
    unsigned c = (word >> 12) & 7u;
    if (!p || (word & 0x01ff80ffu) != 0x00140000u || !v || v > CV_VOICES ||
        c > CV_AIR) return 0;
    p->voice = v;
    p->character = c;
    p->pre_delay = shoreline_dial(word);
    return 1;
}

/* Explicit selection only. A deliberate return to stock clears the tag. */
static inline int shoreline_encode(const CVerbParams *p, uint32_t *word) {
    if (!p || !word || p->pre_delay > 127u || p->voice > CV_VOICES ||
        p->character > CV_AIR) return 0;
    *word = ((uint32_t)p->pre_delay ^ 64u) << 25;
    if (p->voice) {
        *word |= 0x00140000u | ((uint32_t)p->voice << 8) |
                 ((uint32_t)p->character << 12);
    }
    return 1;
}
#endif
