/*
 * Digimon World Re:Digitize Decode (CTR-P-ADJJ / Title ID 00040000000afc00)
 * Manual C Overrides & Hooks (src/recompiled/patches/)
 *
 * This file is passed to `3dsrecomp build --overrides src/recompiled/patches/`.
 * Keep ALL hand-written fixes, native replacements, and instrumentation hooks here,
 * NEVER inside `src/recompiled/generated/`, so regenerating C code never overwrites
 * manual work.
 *
 * ABI reference: fearkov/3dsrecomp (RECOMP_ABI v8)
 *   - Arguments: ctx->r[0..3] and guest stack (ctx->r[13])
 *   - Return value: ctx->r[0]
 *   - Return control: RETURN_TO(ctx->r[14])
 *   - Chain original function: TAIL_CALL(RECOMP_ORIGINAL(0xADDR)) or CALL(...)
 *   - Odd address indicates Thumb mode.
 */

#include "overrides.h"

/*
 * Placeholder anchor so this translation unit always compiles cleanly even
 * before title-specific overrides are enabled. Add RECOMP_OVERRIDE(0x...)
 * blocks below as profiling or bugfixes identify hot/problematic functions.
 *
 * Example (disabled):
 *
 * RECOMP_OVERRIDE(0x00100000) {
 *     TAIL_CALL(RECOMP_ORIGINAL(0x00100000));
 * }
 */
static const int dwrd_patches_anchor = 0;
