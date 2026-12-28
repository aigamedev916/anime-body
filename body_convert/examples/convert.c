/* Example that builds one person from C and writes a VRM.
 *   cargo build --release
 *   cc -std=c99 -Wall -Wextra -pedantic -Iinclude examples/convert.c -Ltarget/release -lbody_convert -o target/convert_c
 *   LD_LIBRARY_PATH=target/release target/convert_c body_gen.bin out.vrm
 */
#include "body_convert.h"
#include <stdio.h>
#include <stdlib.h>

/* Credit required for models made from the bundled data, and where the full terms of use are */
#define CREDIT "3D model: anime-body (Model Data Terms 1.1) https://github.com/aigamedev916/anime-body"
#define TERMS "https://github.com/aigamedev916/anime-body/blob/v0.2.0/LICENSE-MODEL.md"

static int failed(const char *why)
{
    fprintf(stderr, "%s\n", why);
    return 1;
}

int main(int count, char **words)
{
    body_convert_meta meta = {0};
    body_gen_library *library = NULL;
    body_gen_params *params;
    body_gen_model *model;
    uint8_t *bytes = NULL, *vrm;
    size_t size = 0;
    long end;
    FILE *f;

    if (count != 3 || !(f = fopen(words[1], "rb"))) {
        fprintf(stderr, "Usage: convert_c <body_gen.bin> <output.vrm>\n");
        return 1;
    }
    if (fseek(f, 0, SEEK_END) == 0 && (end = ftell(f)) > 0 && fseek(f, 0, SEEK_SET) == 0 && (bytes = malloc((size_t)end)) != NULL)
        library = body_gen_load(bytes, fread(bytes, 1, (size_t)end, f));
    fclose(f);
    free(bytes);
    if (!library)
        return failed(body_gen_error());
    params = body_gen_params_new();
    model = body_gen_build(library, params, BODY_GEN_LIGHT);
    if (!model)
        return failed(body_gen_error());

    meta.name = "Sample";
    meta.authors = "Sample author\nanime-body";
    meta.avatar = BODY_CONVERT_ONLY_AUTHOR;
    meta.violent = meta.sexual = meta.political_or_religious = meta.antisocial_or_hate = meta.redistribution = BODY_CONVERT_NO;
    meta.commercial = BODY_CONVERT_CORPORATION;
    meta.credit = BODY_CONVERT_CREDIT_REQUIRED;
    meta.modification = BODY_CONVERT_MODIFICATION;
    meta.copyright = CREDIT " Terms: " TERMS;
    meta.other_license_url = TERMS;
    vrm = body_convert_vrm1(model, &meta, 1, &size);
    if (!vrm)
        return failed(body_convert_error());
    f = fopen(words[2], "wb");
    if (!f || fwrite(vrm, 1, size, f) != size || fclose(f) != 0) {
        fprintf(stderr, "Could not write to %s\n", words[2]);
        return 1;
    }
    printf("%s %.1f MB\n", words[2], size / 1e6);

    body_convert_free(vrm, size);
    body_gen_model_free(model);
    body_gen_params_free(params);
    body_gen_free(library);
    return 0;
}
