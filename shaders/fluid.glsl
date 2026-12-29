// Nested moving flow fields with thin-film highlights.
vec3 scene(vec2 p) {
    float t=time*0.22;
    vec2 q=rot(0.55)*p*2.7;
    for(int i=1;i<=6;i++){
        float k=float(i);
        q+=0.68/k*vec2(sin(k*q.y+t+0.6*k),cos(k*q.x-t*0.75+k));
        q=rot(0.35+0.08*sin(t*0.23))*q;
    }
    float f=1.6*q.y+q.x+0.33*sin(2.7*q.x-t)+0.35*sound.x;
    float s=sin(f);
    vec3 deep=vec3(0.011,0.023,0.086);
    vec3 jade=mix(vec3(0.036,0.43,0.52),vec3(0.04,0.6,0.61),daylight);
    vec3 c=mix(deep,jade,smoothstep(-0.55,0.95,s));
    c=mix(c,vec3(0.66,0.21,0.38),smoothstep(0.32,0.98,cos(1.23*f+t*0.32)));
    float shine=pow(0.5+0.5*cos(3.0*f),13.);
    c+=vec3(1.,0.71,0.46)*shine*(0.35+sound.y*0.54);
    c+=vec3(0.31,0.86,1.)*pow(0.5+0.5*cos(12.*f),6.)*0.095;
    return c*(0.64+0.35*cos(q.x+q.y));
}
