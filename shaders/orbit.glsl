// The same sphere normal drives the terminator, weather bands and city lights.
vec3 scene(vec2 p) {
    float t=time*0.015;
    vec2 v=rot(-0.25)*(p-vec2(0.13,-0.41))/0.705;
    float r=length(v);
    vec3 n=vec3(v,sqrt(max(0.,1.-r*r)));
    vec3 sun=normalize(vec3(-0.66,0.68,-0.31+daylight*0.16));
    float ndl=dot(n,sun);
    float lit=smoothstep(-0.13,0.46,ndl);
    float d=abs(r-1.);
    float limb=max(0.,dot(normalize(v+0.00001),normalize(sun.xy)));
    float a=pow(limb,8.);
    vec3 blue=vec3(0.13,0.52,1.0);
    vec3 c=vec3(0.004,0.009,0.025);
    if(r>1.){
        float dust=fbm(p*3.+vec2(t,0.))+0.2*fbm(p*14.);
        c+=vec3(0.11,0.14,0.24)*pow(dust,4.)+vec3(0.8,0.9,1.)*
           (sparkles(p*76.,5.,0.07)*0.7+sparkles(p*28.,6.,0.061));
        c+=blue*a*0.42*exp(-d*7.);
    } else {
        vec2 uv=vec2(atan(n.x,n.z)+t,asin(n.y))*3.;
        float land=fbm(uv+fbm(uv*2.7)*0.35);
        float coast=smoothstep(0.47,0.50,land);
        float rock=fbm(uv*16.);
        vec3 ground=mix(vec3(0.012,0.065,0.16), vec3(0.21,0.27,0.28)*rock,coast);
        float cloud=fbm(uv*vec2(3.1,5.3)+vec2(rock*0.44-t*0.6,land*1.1));
        cloud=smoothstep(0.46,0.81,cloud)*smoothstep(0.08,0.7,rock);
        c=mix(ground,vec3(0.83,0.92,1.),cloud)*(0.07+lit*0.9);
        c+=blue*(0.05+lit*0.56)*pow(1.-n.z,2.4);
        float lights=smoothstep(0.59,0.88,noise(uv*91.))*smoothstep(0.53,0.63,rock)
                     *coast*(1.-lit)*(1.-cloud);
        c+=vec3(1.,0.59,0.23)*lights*(1.+sound.y);
    }
    c+=blue*(0.1+0.9*a)*exp(-d*56.)*(0.85+sound.x*0.6);
    c+=vec3(0.69,0.9,1.)*(0.12+0.86*a)*exp(-d*325.);
    vec2 flare=p-(rot(0.25)*normalize(sun.xy)*0.705+vec2(0.13,-0.41));
    float glow=0.019/(0.01+length(flare));
    glow+=exp(-abs(flare.y)*410.-abs(flare.x)*5.)*0.45;
    return c+vec3(0.64,0.86,1.)*glow*(1.+0.7*sound.x);
}
