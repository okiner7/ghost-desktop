// A miniature waterfront. Fold the skyline at the shoreline and perturb its reflection.
vec3 scene(vec2 p) {
    float t=time;
    float y=p.y+0.205;
    float water=max(0.,-y);
    float ripple=noise(vec2(p.x*62.,y*360.+t*2.2))-0.5;
    float wave=noise(vec2(p.x*18.+t*0.4,y*160.-t*1.65))-0.5;
    vec2 q=vec2(p.x,abs(y));
    if(y<0.){
        q+=vec2(ripple*0.12+wave*0.06,0.075*wave)*sqrt(water*6.);
        q.y=max(0.,q.y*0.86);
    }
    float light=exp(-abs(q.x-0.18)*1.95);
    vec3 horizon=mix(vec3(0.68,0.21,0.41),vec3(1.,0.54,0.37),daylight);
    vec3 top=mix(vec3(0.027,0.027,0.105),vec3(0.09,0.24,0.44),daylight);
    vec3 c=mix(top,horizon,exp(-q.y*3.8)*(0.42+1.12*light));
    vec2 moon=q-vec2(0.187,0.427);
    float d=length(moon);
    vec3 amber=vec3(1.0,0.60,0.39);
    c+=amber*exp(-d*7.)*0.37;
    c=mix(c,vec3(1.,0.84,0.67),1.-smoothstep(0.076,0.077,d));
    float cloud=fbm(q*vec2(3.5,13.)+vec2(t*0.022,2.));
    c=mix(c,vec3(0.065,0.041,0.147),smoothstep(0.42,0.79,cloud)*0.69);
    c+=sparkles(q*43.,8.,0.035)*0.45*(1.-daylight);
    for(int i=0;i<5;i++){
        float z=float(i);
        float width=0.030+0.013*z;
        float x=(q.x+z*2.41+pan*z*0.10)/width;
        float b=floor(x);
        float u=fract(x);
        vec2 id=vec2(b,z+7.);
        float h=hash(id);
        float side=hash(id-38.);
        float height=(0.076+0.244*h*h+0.04*side)*(1.-0.16*z);
        height*=1.-0.34*exp(-5.*abs(q.x-0.18));
        float mast=abs(u-0.5)*width;
        float roof=q.y-height;
        vec3 pink=vec3(1.,0.094,0.36);
        vec3 ice=vec3(0.10,0.78,1.);
        vec3 neon=mix(ice,pink,step(0.53,side));
        if(h>0.72 && mast<0.0008 && roof<0.034) c=vec3(0.14,0.093,0.19);
        if(h>0.72 && abs(roof-0.034)<0.02)
            c+=pink*exp(-length(vec2(mast,roof-0.034))*404.)*(0.7+0.3*sin(2.*t+b));
        if(u>0.95 || roof>0. || (u<0.28 && roof> -0.01 && h>0.45)) continue;
        vec3 building=mix(vec3(0.31,0.16,0.32),vec3(0.014,0.018,0.059),smoothstep(-1.,3.,z));
        building*=0.69+0.4*side+0.31*step(u,0.27);
        vec2 grid=vec2(u*(7.+z*1.8),q.y*(157.-z*14.));
        vec2 window=abs(fract(grid)-0.5);
        float lit=hash(floor(grid)+id*2.73);
        float brightness=smoothstep(0.59,1.,lit)*step(window.x,0.32)*step(window.y,0.21);
        vec3 bulb=mix(vec3(1.,0.6,0.31),vec3(0.34,0.66,1.),step(0.33,h));
        building+=bulb*brightness*(0.35+z*0.065);
        float stripe=(side>0.5)?abs(u-0.82)*width:abs(roof+0.015);
        if(h>0.38 && z>0.5) building+=neon*(0.36*exp(-stripe*132.)+exp(-stripe*885.))*(0.72+sound.x);
        c=building+vec3(0.18,0.055,0.16)*exp(-q.y*11.)*(1.-z*0.24);
    }
    c+=vec3(1.,0.46,0.27)*exp(-q.y*255.)*(0.20+0.86*noise(vec2(q.x*115.,0.)));
    if(y<0.) {
        c*=0.69+0.42*wave+0.30*ripple;
        c+=vec3(0.08,0.15,0.32)*pow(max(0.,wave+ripple),2.);
        c*=exp(-water*2.9);
    }
    return c;
}
