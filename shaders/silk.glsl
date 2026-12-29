// Bands of anisotropic light sliding over dark folds.
vec3 scene(vec2 p) {
    float t=time*0.21;
    vec2 q=rot(-0.45+0.19*sin(t*0.4))*p;
    q.y+=0.19*sin(3.3*q.x+t)+0.085*sin(5.2*q.x-1.6*t);
    q.x+=0.19*sin(q.y*4.5-0.4*t);
    float warp=sin(q.x*3.1+q.y*4.8+t*1.1);
    float f=5.1*q.y+0.54*warp+0.28*sin(q.x*6.-t)+0.17*sin(q.y*13.+t);
    float fold=sin(3.1*f+sin(2.1*f+q.x*3.));
    float rim=pow(0.5+0.5*fold,10.);
    float light=0.47+0.38*sin(q.x*4.+q.y*2.+t)+0.14*daylight;
    float satin=pow(0.5+0.5*sin(f*3.1+1.2+sin(2.1*f+q.x*3.)),3.);
    vec3 tint=mix(vec3(0.56,0.66,0.85),vec3(0.98,0.92,0.83),0.5+0.5*warp);
    vec3 c=vec3(0.01,0.011,0.016)+tint*(0.038+0.11*satin+0.68*rim)*light;
    c+=tint*0.085*(0.35+sound.y)*pow(0.5+0.5*sin(f*6.2),8.);
    return c*(0.95+0.18*sound.x);
}
