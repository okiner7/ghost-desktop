float rain(vec2 p,float scale) {
    p.x-=0.18*p.y;
    p*=vec2(96.,6.)*scale;
    p.y+=time*5.2*scale+hash(vec2(floor(p.x),scale))*60.;
    float h=hash(floor(p));
    vec2 q=fract(p)-0.5;
    return smoothstep(0.80,1.,h)*(1.-smoothstep(0.,0.07,abs(q.x)))
         * (1.-smoothstep(0.,0.44,abs(q.y)));
}
void main() {
    vec2 p=(gl_FragCoord.xy-0.5*resolution)/resolution.y;
    vec3 c=scene(p+vec2(pan,0));
    if(weather==1){
        c+=vec3(0.42,0.60,0.77)*(rain(p,1.)+0.48*rain(p+1.,1.62));
    } else if(weather==2) {
        for(int i=0;i<4;i++){
            float z=float(i)+1.;
            vec2 q=p*(33./z)+vec2(0.3*sin(time+z+p.y*4.)-time*0.24,time*(0.8+0.1*z));
            c+=sparkles(q,z,0.07)*0.95;
        }
    } else if(weather==3) {
        float mist=fbm(p*vec2(3.,7.)-vec2(time*0.075,0.));
        c=mix(c,vec3(0.6,0.72,0.8),smoothstep(0.,1.,mist-p.y*0.5)*0.52);
    }
    vec2 uv=gl_FragCoord.xy/resolution-0.5;
    c*=1.-0.66*dot(uv,uv);
    c+=(hash(gl_FragCoord.xy)-0.5)/240.;
    fragColor=vec4(clamp(c,0.,1.),1.);
}
