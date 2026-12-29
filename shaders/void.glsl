// A particle disk curved around an eclipsed core.
vec3 scene(vec2 p) {
    float t=time*0.055;
    vec2 q=rot(-0.30-0.06*sin(t))*p;
    float r=length(q);
    float radius=0.166+0.009*sound.x;
    float d=r-radius;
    vec3 violet=mix(vec3(0.46,0.27,1.),vec3(0.26,0.58,1.),daylight);
    float phase=atan(q.y,q.x);
    vec2 bent=q*(1.-0.019/(r*r+0.012));
    float stars=0.;
    for(int i=1;i<=4;i++) {
        float z=float(i);
        vec2 uv=rot(t/z)*bent*(z*19.);
        stars+=sparkles(uv,z,0.089)*(0.85-z*0.135);
    }
    vec3 c=vec3(0.008,0.004,0.019)+stars*vec3(0.71,0.78,1.);
    float halo=0.27*exp(-abs(d)*13.)+0.42*exp(-abs(d)*66.);
    float edge=exp(-abs(d)*580.);
    float a=0.7+0.3*cos(phase-0.7+t);
    c+=violet*halo*a+vec3(0.91,0.90,1.)*edge;
    c*=smoothstep(-0.019,0.,d);
    vec2 disk=vec2(q.x,q.y*5.+0.42*exp(-q.x*q.x*12.));
    float dist=length(disk);
    float angle=atan(disk.y,disk.x);
    float path=angle+t*3./(dist+0.25);
    float dust=fbm(vec2(dist*27.,cos(path)*2.1)+sin(path));
    float belt=exp(-max(0.,dist-0.22)*4.5)*smoothstep(0.156,0.24,dist);
    float mask=smoothstep(-0.03,0.04,q.y);
    float visibility=mix(1.,smoothstep(0.0,0.04,d),mask);
    float particles=sparkles(vec2(dist*98.,path*24.),11.,0.18);
    c+=mix(violet,vec3(1.,0.84,1.),dust*dust)*belt*visibility*
       (dust*dust*2.6+particles*3.)*(1.+sound.x);
    return c;
}
