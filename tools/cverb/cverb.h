/* Portable C99 interface to the Twelve Rack T14 Shoreline reverb. */
#ifndef CVERB_H
#define CVERB_H

#include <stdint.h>

enum {
    CV_STOCK, CV_ROOM, CV_PLATE, CV_HALL, CV_CAVE, CV_STUDIO_111,
    CV_BRIGHT, CV_DARK, CV_SILO, CV_SURF, CV_CLOUD
};
enum { CV_OFF, CV_WARM, CV_VINTAGE, CV_LUSH, CV_AIR };
enum { CV_BLOCK = 16, CV_VOICES = 10 };

typedef struct {
    unsigned voice, character;
    unsigned pre_delay, decay, tone, mix; /* 0..127 */
} CVerbParams;

/* Persistent storage. Treat all fields as private, one instance per insert. */
typedef struct {
    float history[1792];
    unsigned pos, lag[12];
    float tap[12];
} CVerbStream;

typedef struct {
    CVerbStream room;
    float delay[1798], damp[4], gain[4], hf, late;
    unsigned pos[4];
} CVerbHall;

typedef struct {
    float x[32];
    unsigned idx[3];
    float hp, spare, flavor, mid[96];
} CVerbSend;

typedef struct {
    float x[48], mid[19];
} CVerbReturn;

typedef struct {
    CVerbHall hall;
    float reserved[190]; /* Retain original workspace offsets for porting. */
    CVerbSend send;
    CVerbReturn left, right;
} CVerbWet;

typedef struct {
    CVerbWet wet;
    float mix;
    unsigned ready;
} CVerbInstance;

typedef struct {
    unsigned voice, rate, cleared, last_pd, last_d, last_t, valid;
    CVerbInstance fx;
} CVerb;

const char *cverb_name(unsigned voice);
void cverb_reset(CVerb *s);

/* Call after reset or zero initialization. Zero means outputs were written.
   One means the caller must render its normal stock effect or pass through.
   Both output planes must be distinct. In-place processing is supported. */
int cverb_process(CVerb *s, unsigned rate, const CVerbParams *p,
                  const float *const in[2], float *const out[2]);
#endif
