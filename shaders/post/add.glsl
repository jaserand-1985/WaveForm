#version 330 core
// Adds one sub-frame that was drawn on a sheet of its own to its picture (engine/src/render.rs: a scene with ribbons).
uniform sampler2D u_sheet;
uniform float u_weight;      // this sub-frame's share
out vec4 o;

void main(){ o = texelFetch(u_sheet, ivec2(gl_FragCoord.xy), 0) * u_weight; }
