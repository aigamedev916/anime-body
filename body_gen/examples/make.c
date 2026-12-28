/* Sample of building one person from C.
 *   cargo build --release
 *   cc -std=c99 -Wall -Wextra -pedantic -Iinclude examples/make.c -Ltarget/release -lbody_gen -o target/make_c
 *   LD_LIBRARY_PATH=target/release target/make_c body_gen.bin height_cm=165 waist_cm=52
 */
#include "body_gen.h"
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static int failed(void)
{
    fprintf(stderr, "%s\n", body_gen_error());
    return 1;
}

static uint8_t *whole_file(const char *name, size_t *size)
{
    FILE *f = fopen(name, "rb");
    uint8_t *bytes = NULL;
    long end;
    if (!f)
        return NULL;
    if (fseek(f, 0, SEEK_END) == 0 && (end = ftell(f)) > 0 && fseek(f, 0, SEEK_SET) == 0 && (bytes = malloc((size_t)end)) != NULL) {
        *size = fread(bytes, 1, (size_t)end, f);
    }
    fclose(f);
    return bytes;
}

int main(int count, char **words)
{
    size_t size = 0, points, triangles, i;
    uint8_t *bytes = count > 1 ? whole_file(words[1], &size) : NULL;
    body_gen_library *library;
    body_gen_params *params;
    body_gen_model *model;
    const float *place;
    float top = 0;
    int k;

    if (!bytes) {
        fprintf(stderr, "Usage: make_c <body_gen.bin> [height_cm=165 ...]\n");
        return 1;
    }
    library = body_gen_load(bytes, size);
    free(bytes);
    if (!library)
        return failed();

    params = body_gen_params_new();
    for (k = 2; k < count; k++) {
        char *value = strchr(words[k], '=');
        if (!value) {
            fprintf(stderr, "Write items like height_cm=165\n");
            return 1;
        }
        *value++ = '\0';
        if (body_gen_set(params, words[k], atof(value)) != 0)
            return failed();
    }

    model = body_gen_build(library, params, BODY_GEN_LIGHT);
    if (!model)
        return failed();
    place = body_gen_table(model, "points", &points);
    if (!place || !body_gen_table(model, "triangles", &triangles))
        return failed();
    for (i = 0; i < points; i++)
        if (place[3 * i + 1] > top)
            top = place[3 * i + 1];
    printf("%zu triangles, %zu points, height %.2f cm\n", triangles, points, 100.0 * top);

    body_gen_model_free(model);
    body_gen_params_free(params);
    body_gen_free(library);
    return 0;
}
