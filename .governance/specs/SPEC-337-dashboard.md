# Dashboard readability (#337)

Active extension to SPEC-320 VIS-1/3 and SPEC-326 VIEW-2.

## D1 · Visual hierarchy

Use a neutral panel surface. Indicate focus at the border and current row.
Keep adjacent service metrics separable, bound the width of each meter and
show running state independently from health. Use wide space for useful
runtime columns. Preserve unknown, missing, zero and partial observations.
Keep sparse history compact and inspectable without inventing samples.

## D2 · Interaction and proof

Preserve keyboard, mouse, paging, resize and historical inspection. Exercise
the 17-service, three-observation report around 240×54 cells and minimum
80×21 bodies. Inspect rendered cells, run locked tests, format, lint and
build. No change to acquisition, API, observations, launch or release.

## D3 · Shell background

The reported wide dashboard also exposes the default terminal background
between navigation tabs and connection controls. Paint the cleared header
on all views, keeping active tabs, connection badge and hit areas intact.
Check a wide frame in the executable and verify terminal restoration.
