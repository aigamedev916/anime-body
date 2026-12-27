/* C interface of the library that turns body_gen models into the contents of GLB and VRM 1.0 files.
 *
 * - This library (libbody_convert) also contains all body_gen functions. Do not link libbody_gen with it
 * - All strings are UTF-8. Files are never touched. Writing the result to a file is up to the caller
 * - Returns a null pointer on failure. body_convert_error() gives the reason in English
 * - Free returned contents by passing them with their size to body_convert_free()
 * See examples/convert.c for usage
 */
#ifndef BODY_CONVERT_H
#define BODY_CONVERT_H

#include "../../body_gen/include/body_gen.h"

#ifdef __cplusplus
extern "C" {
#endif

/* Terms of use numbers. 0 means "not set" and is an error */
enum { BODY_CONVERT_NO = 1, BODY_CONVERT_YES = 2 };
enum { BODY_CONVERT_ONLY_AUTHOR = 1, BODY_CONVERT_ONLY_LICENSED = 2, BODY_CONVERT_EVERYONE = 3 };
enum { BODY_CONVERT_PERSONAL_NON_PROFIT = 1, BODY_CONVERT_PERSONAL_PROFIT = 2, BODY_CONVERT_CORPORATION = 3 };
enum { BODY_CONVERT_CREDIT_REQUIRED = 1, BODY_CONVERT_CREDIT_UNNECESSARY = 2 };
enum { BODY_CONVERT_NO_MODIFICATION = 1, BODY_CONVERT_MODIFICATION = 2, BODY_CONVERT_MODIFICATION_REDISTRIBUTION = 3 };

/* Information written to the VRM. Start with {0} and set everything down to modification. The rest may be NULL */
typedef struct body_convert_meta {
    const char *name;           /* model name */
    const char *authors;        /* authors, separated by newlines */
    int avatar;                 /* who may use it as an avatar */
    int violent;                /* excessive violence (NO or YES, like those below) */
    int sexual;                 /* excessively sexual content */
    int commercial;             /* commercial use */
    int political_or_religious; /* political or religious use */
    int antisocial_or_hate;     /* antisocial or hateful use */
    int credit;                 /* credit */
    int redistribution;         /* redistribution */
    int modification;           /* modification */
    const char *version;
    const char *copyright;
    const char *contact;
    const char *references;     /* newline separated */
    const char *third_party_licenses;
    const char *other_license_url;
} body_convert_meta;

/* Why the last conversion function called on this thread failed. Empty if it succeeded. Valid until the next call */
const char *body_convert_error(void);

/* Makes the contents. If inner is 0, the underwear is not colored. size receives the size.
 * copyright is the copyright or terms of use notice written to the GLB. NULL writes nothing */
uint8_t *body_convert_glb(const body_gen_model *model, const char *copyright, int inner, size_t *size);
uint8_t *body_convert_vrm1(const body_gen_model *model, const body_convert_meta *meta, int inner, size_t *size);
/* Skin settings that do not fit in the GLB. Shadows also use the per-point GLB value _SHADE (table "shade" in body_gen.h). name is "matcap.png", "light_head.png" or "skin.json" */
uint8_t *body_convert_matcap_file(const body_gen_model *model, const char *name, size_t *size);
void body_convert_free(uint8_t *bytes, size_t size);

#ifdef __cplusplus
}
#endif
#endif
