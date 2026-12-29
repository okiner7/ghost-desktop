#version 300 es
precision highp float;
precision highp int;

out vec4 fragColor;
uniform vec2 resolution;
uniform float time;
uniform float daylight;
uniform vec2 sound;  // bass and full-band envelope
uniform float pan;
uniform int weather;

const float PI = 3.14159265;
mat2 rot(float a) { float c=cos(a), s=sin(a); return mat2(c,s,-s,c); }
float hash(vec2 p) {
    vec3 v = fract(p.xyx * vec3(0.1031,0.1030,0.0973));
    v += dot(v,v.yzx + 33.33);
    return fract((v.x+v.y)*v.z);
}
float noise(vec2 p) {
    vec2 i=floor(p), f=fract(p);
    f=f*f*(3.0-2.0*f);
    return mix(mix(hash(i),hash(i+vec2(1,0)),f.x),
               mix(hash(i+vec2(0,1)),hash(i+vec2(1)),f.x),f.y);
}
float fbm(vec2 p) {
    float a=0.5, v=0.;
    for(int i=0;i<5;i++){
        v+=a*noise(p);
        p=mat2(1.64,1.21,-1.21,1.64)*p+13.3;
        a*=0.5;
    }
    return v;
}
float sparkles(vec2 p, float seed, float radius) {
    vec2 id=floor(p);
    float h=hash(id+seed);
    vec2 off=vec2(h,hash(id-seed+7.13))*0.7+0.15;
    float d=length(fract(p)-off);
    float core=1.-smoothstep(0.,radius,d);
    return (core+0.15*exp(-20.*d))*smoothstep(0.72,1.,h)
        *(0.75+0.25*sin(2.*time+300.*h));
}
