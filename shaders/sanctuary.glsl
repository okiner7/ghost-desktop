// Layers of ridgelines, with the closest firs drawn one branch tier at a time.
float fir(vec2 p,float seed) {
    float x=abs(p.x);
    float taper=1.-p.y;
    float tier=fract(10.*p.y+seed);
    float width=0.25*taper*(0.62+0.38*tier);
    width*=0.80+0.31*hash(vec2(floor(p.y*110.),seed));
    return step(x,max(0.008,width))*step(p.y,1.);
}

vec3 scene(vec2 p) {
    float t=time*0.06;
    vec2 sun=p-vec2(-0.19,0.17);
    float d=length(sun);
    vec3 glow=mix(vec3(0.40,0.65,0.75),vec3(1.,0.74,0.38),daylight);
    vec3 fog=mix(vec3(0.21,0.36,0.43),vec3(0.74,0.68,0.49),daylight);
    vec3 sky=mix(vec3(0.028,0.070,0.15),vec3(0.36,0.56,0.61),daylight);
    vec3 c=mix(fog,sky,smoothstep(-0.18,0.53,p.y));
    c+=glow*(0.64*exp(-d*4.5)+0.87*(1.-smoothstep(0.047,0.048,d)));
    c+=glow*0.21*(fbm(vec2(p.x*3.+t*0.12,p.y*16.))-0.46);
    c+=sparkles(p*41.,3.2,0.038)*0.46*(1.-daylight);
    for(int i=0;i<7;i++){
        float z=float(i)/6.;
        float x=p.x+(pan*0.8+t*0.035)*z+float(i)*9.61;
        float ridge=0.14-0.58*z+0.17*abs(p.x+0.12)
                   +0.19*(noise(vec2(x*2.,z*33.))-0.5)
                   +0.055*(noise(vec2(x*14.,z))-0.5);
        float spacing=0.007+0.116*pow(z,4.);
        float id=floor(x/spacing);
        float seed=hash(vec2(id,z+1.));
        float height=spacing*(1.9+2.85*seed)*(0.65+0.8*abs(p.x+0.12));
        float trunk=(fract(x/spacing)-0.5)*spacing;
        float y=p.y-ridge;
        if(y>0. && (y>height || fir(vec2(trunk,y)/height,seed)<0.5)) continue;
        vec3 dark=vec3(0.006,0.038,0.055);
        float haze=exp(-2.2*z)*(0.84+0.35*noise(p*6.+t*0.51));
        c=mix(dark,fog,haze);
        c+=glow*exp(-d*3.4)*0.78*(1.-z);
        c+=fog*(1.-z)*smoothstep(0.0,0.21,-y)*0.42;
    }
    float ray=noise(vec2(atan(sun.x,-sun.y)*18.+t,t*0.15));
    c+=glow*0.13*ray*exp(-d*3.5)*smoothstep(0.,0.4,-sun.y);
    for(int i=0;i<3;i++){
        float z=float(i)+1.;
        vec2 uv=p*(8.+4.*z)+vec2(0.21*sin(t*4.+p.y*6.+z),-t*z);
        c+=vec3(1.,0.89,0.32)*sparkles(uv,z,0.048)*smoothstep(0.,0.26,-p.y)*(0.86+sound.y);
    }
    return c;
}
