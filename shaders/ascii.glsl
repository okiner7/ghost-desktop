#version 300 es
precision highp float;
precision highp int;
uniform highp sampler2D cells;
uniform highp sampler2D font;
uniform vec2 resolution;
uniform int scale;
out vec4 fragColor;

void main() {
    // The Rust grid is top-down. Anchor every glyph to whole screen pixels.
    ivec2 grid=textureSize(cells,0);
    ivec2 block=ivec2(6,9)*scale;
    ivec2 start=(ivec2(resolution)-grid*block)/2;
    ivec2 pos=ivec2(gl_FragCoord.x,resolution.y-gl_FragCoord.y)-start;
    if(any(lessThan(pos,ivec2(0))) || any(greaterThanEqual(pos,grid*block))) {
        fragColor=vec4(0.,0.,0.,1.);
        return;
    }
    vec4 cell=texelFetch(cells,pos/block,0);
    int code=int(round(cell.a*255.));
    ivec2 pixel=(pos%block)/scale;
    float ink=texelFetch(font,ivec2(code*6+pixel.x,pixel.y),0).r;
    // The underlying ink field gives bright glyphs a faint, local phosphor glow.
    vec2 uv=(vec2(pos)+0.5)/vec2(grid*block);
    vec3 field=texture(cells,uv).rgb;
    vec2 spread=vec2(1.48,1.05)/vec2(grid);
    vec3 haze=0.25*(texture(cells,uv+spread).rgb + texture(cells,uv-spread).rgb
             + texture(cells,uv+spread*vec2(1.,-1.)).rgb + texture(cells,uv+spread*vec2(-1.,1.)).rgb);
    vec3 glow=0.14*field*field+0.145*haze;
    fragColor=vec4(cell.rgb*ink+glow,1.);
}
