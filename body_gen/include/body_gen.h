/* C entry points of the library that builds a human body model in memory from numbers such as height, girth and face width.
 *
 * - All strings are UTF-8. Lengths are m, up is +Y, the face points to +Z (body left is +X), soles at y=0, arms stretched straight out to the sides
 * - On failure, a function returns a nonzero number or a null pointer. body_gen_error_code() gives the reason as a number, body_gen_error() in English
 *     1 data file, 2 unknown item, 3 out of range, 4 cannot fit the girths, 5 argument, 6 bug inside the library (in WebAssembly, 6 is not returned; it becomes a JavaScript exception)
 * - Release returned pointers with the matching _free. Passing null is allowed
 * - The loaded data (body_gen_library) may be used from many threads at once
 * The sample usage is examples/make.c; the list of items and ranges is in README.md
 */
#ifndef BODY_GEN_H
#define BODY_GEN_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef struct body_gen_library body_gen_library; /* Loaded data. One is enough to build any number of people */
typedef struct body_gen_params body_gen_params;   /* Input for one person. Items not set have the standard body value */
typedef struct body_gen_model body_gen_model;     /* A built model */

#define BODY_GEN_ITEMS 38      /* Number of items */
/* How fine the mesh is. The counts change a little from version to version */
#define BODY_GEN_ORIGINAL 0u   /* The mesh as made, not reduced: about 530,000 triangles */
#define BODY_GEN_LIGHT 1u      /* Reduced to about 80,000 triangles */
#define BODY_GEN_STANDARD 2u   /* Reduced to about 150,000 triangles. Not related to the standard body */

/* Why the last function called on this thread failed (except _free, body_gen_alloc, body_gen_item_names, body_gen_item_labels and these two). The number is 0 on success. The description is an empty string on success and valid until the next call */
int body_gen_error_code(void);
const char *body_gen_error(void);

/* Reads the contents of the data file (body_gen.bin). bytes may be discarded afterward */
body_gen_library *body_gen_load(const uint8_t *bytes, size_t size);
void body_gen_free(body_gen_library *library);

/* Make an input: the standard body / one that varies only the items in names (comma-separated) from the seed seed */
body_gen_params *body_gen_params_new(void);
body_gen_params *body_gen_params_random(uint64_t seed, const char *names);
void body_gen_params_free(body_gen_params *params);

/* Standard body value and widest range of an item. Pass NULL for what you do not need. For items whose range is narrowed by another item's value, like bust and waist, use body_gen_get */
int body_gen_item(const char *name, double *standard, double *min, double *max);
/* All item names and English labels. Separated by newlines, with a final 0. Both in the same order (that of the items table in README.md). Do not free */
const char *body_gen_item_names(void);
const char *body_gen_item_labels(void);
/* Changes one item. A value out of range is an error, not rounded */
int body_gen_set(body_gen_params *params, const char *name, double value);
/* Multiplies all six girth items by the same number */
int body_gen_scale_girths(body_gen_params *params, double factor);
/* When a combination of items is out of range, moves only bust, hips, shoulder width, eye width, eye opening and iris size until in range. moved receives the number of items moved (may be NULL).
 * body_gen_build does not move them by itself and returns an error. An item left at the standard value can go out of range because others changed */
int body_gen_fit(body_gen_params *params, size_t *moved);
/* Current value of an item, and the range allowed with the other items as they are. Pass NULL for what you do not need.
 * If the other items are already a combination out of range, min may exceed max (changing this item alone does not fix it) */
int body_gen_get(const body_gen_params *params, const char *name, double *value, double *min, double *max);

/* Builds one person. triangles is BODY_GEN_LIGHT, BODY_GEN_STANDARD or BODY_GEN_ORIGINAL */
body_gen_model *body_gen_build(const body_gen_library *library, const body_gen_params *params, uint32_t triangles);
/* Builds only the positions of points (points) and bones (bone_name, bone_parent, bone_place, bone_twist_of, bone_twist_share). Values are the same as body_gen_build; the other tables are empty.
 * Triangles, weights and UV do not change with the body shape, so build once with body_gen_build and you can rebuild just the positions quickly */
body_gen_model *body_gen_build_shape(const body_gen_library *library, const body_gen_params *params, uint32_t triangles);
void body_gen_model_free(body_gen_model *model);

/* Gets one table from the model. rows receives the number of rows (NULL if not needed). Valid until the model is freed
 *
 *   Name               Contents of one row
 *   points             float[3]    point (m)
 *   normals            float[3]    point normal (length 1)
 *   shade              float[4]    smooth direction (length 1) used only for shadows, and its share (0 to 1). Same for everyone
 *   tangents           float[4]    right direction of the normal map (length 1) and sign. Up is cross(normal, right) × sign
 *   uv                 float[2]    position in the image (0 to 1, origin at the bottom left)
 *   triangles          uint32_t[3] point indices. Counterclockwise seen from the front. Ordered by part
 *   bone_index         uint8_t[4]  indices of the bones that move the point
 *   bone_weight        float[4]    their weights. Sum 1, unused slots 0
 *   part_name          char        part names. Separated by newlines, final 0 (README.md)
 *   part_picture       uint8_t     image that paints the part (0 body, 1 head, 2 parts such as eyes)
 *   part_start         uint32_t    triangles of part i go from part_start[i] to before part_start[i+1] (rows: number of parts + 1)
 *   bone_name          char        bone names (VRM 1.0 humanoid bone names, followed by twist helper bones). Separated by newlines, final 0
 *   bone_parent        int32_t     parent bone index. Parents always come first. The top bone is -1
 *   bone_place         float[3]    joint position (m). Every bone is oriented the same as the body (no rotation)
 *   bone_twist_of      int32_t     for a twist helper bone, index of the bone whose twist is read. Humanoid bones are -1
 *   bone_twist_share   float       share of that twist copied (−1 to 1). Negative is the share of the parent's (the bone_twist_of bone) twist undone. Humanoid bones are 0
 *   expression_name    char        expression names. Separated by newlines, final 0
 *   expression_start   uint32_t    points of expression i go from expression_start[i] to before expression_start[i+1]
 *   expression_point   uint32_t    indices of the moving points
 *   expression_move    float[3]    how far the point moves at expression strength 1 (m)
 *   movement_name, movement_start, movement_point, movement_move    the same four tables for the movements ready for use, as in the GLB of the conversion library:
 *                      the expressions, with those of the eyes split into left and right (blinkLeft, blinkRight), and the gaze (lookLeft, lookRight, lookUp, lookDown).
 *                      Made when one of the four is first asked for
 *   item_value         double      all the input used to build it. Same order as body_gen_item_names
 *
 * Images and materials (the same for everyone, except that the items of the irises change the picture with the eyes; only normal_ differs by triangle count). Images are uint8_t, the contents of PNG files. See README.md for usage
 *   colour_body, colour_head, colour_parts    colors (sRGB). Body (underwear only; without it, skin without underwear), head, parts such as eyes
 *   normal_body, normal_head, normal_parts    normal maps (green is up)
 *   light              uint8_t     share of the nose highlight (grayscale, same positions as the head image)
 *   matcap             uint8_t     skin color looked up by surface direction (sRGB)
 *   skin_colour        float[3]    sRGB 0 to 1. In order: first shadow step, band at the shadow border, second shadow step, nose highlight
 *   skin_number        float       in order: border of the first shadow step, its blur width, band width, border of the second shadow step, its blur width
 */
/* Driving helper bones: take the rotation of bone bone_twist_of (relative to its parent) as a quaternion (x, y, z, w), and rotate the helper bone around the x axis by the angle around the x axis 2·atan2(x, w) (wrapped to −180 to 180 degrees)
 * times bone_twist_share. A positive share is the same as the roll constraint of VRM VRMC_node_constraint.
 * The rotation of bone bone_twist_of is relative to its bone_parent. The parent of a helper bone may be another helper bone (parents always come first, so driving in bone index order works).
 * If not driven, helper bones just move with their parents, and in poses that do not twist the arms or hands the shape is the same either way */
const void *body_gen_table(const body_gen_model *model, const char *name, size_t *rows);

#ifdef __wasm__
/* Only for running in a browser (WebAssembly). Allocates and returns room for things passed from JavaScript (size when returning is the same number as when allocating) */
uint8_t *body_gen_alloc(size_t size);
void body_gen_alloc_free(uint8_t *at, size_t size);
#endif

#ifdef __cplusplus
}
#endif
#endif
