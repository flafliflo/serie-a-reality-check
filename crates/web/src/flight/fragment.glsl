#version 300 es
precision highp float;
precision highp int;
in vec3 pos;
in vec2 uv;
flat in float kind;
uniform int pass;
uniform vec3 eye,home,away;
uniform vec2 field;
uniform mat3 rays;
uniform float opacity,progress;
uniform sampler2D tile;
out vec4 frag;
float hash(vec2 p){return fract(sin(dot(mod(p,8192.),vec2(12.9898,78.233)))*43758.5453);}
float noise(vec2 p){vec2 i=floor(p),f=fract(p); f=f*f*(3.-2.*f);
return mix(mix(hash(i),hash(i+vec2(1,0)),f.x),mix(hash(i+vec2(0,1)),hash(i+1.),f.x),f.y);}
float edge(float d){float aa=max(fwidth(d),.035);return 1.-smoothstep(.07-aa,.07+aa,abs(d));}
float boxLine(vec2 p,vec2 b){vec2 d=abs(p)-b;return edge(length(max(d,0.))+min(max(d.x,d.y),0.));}
void main(){
    if(pass==0){
        float dusk=1.-smoothstep(3000.,95000.,eye.z);
        vec3 sky=mix(vec3(.012,.025,.06),vec3(.17,.25,.39),dusk);
        sky=mix(sky,vec3(.92,.63,.48),dusk*pow(1.-clamp(uv.y,0.,1.),2.));
        vec3 ray=normalize(rays*vec3(uv*2.-1.,1.));
        vec2 p=vec2(atan(ray.y,ray.x),asin(clamp(ray.z,-1.,1.)))*390.;
        float star=step(.996,hash(floor(p)))*(1.-smoothstep(.08,.48,length(fract(p)-.5)));
        vec3 toEarth=-eye/6371000.-vec3(0,0,1);
        float limb=length(cross(toEarth,ray))-1.;
        float halo=exp(-max(limb,0.)*145.)*step(0.,dot(toEarth,ray))*smoothstep(90000.,950000.,eye.z);
        frag=vec4(sky+vec3(star*(1.-dusk))+vec3(.09,.32,.63)*halo,1.);return;
    }
    vec3 n=normalize(pos+vec3(0,0,6371000));
    vec3 sight=normalize(eye-pos);
    float facing=dot(n,sight);
    if(pass==1 || pass==3){
        if(facing<0.)discard;
        if(pass==3){
            // Octaves finer than a pixel fade to their mean, so the globe never glitters.
            float cloud=0.,cell=1100000.,part=.26,pixel=max(length(dFdx(pos.xy)),length(dFdy(pos.xy)));
            for(int i=0;i<6;i++){
                cloud+=part*mix(noise(pos.xy/cell+float(i)*17.3),.5,smoothstep(.15,.5,pixel/cell));
                cell*=.29;part*=.82;
            }
            frag=vec4(.92,.94,1.,smoothstep(.52,.68,cloud)*opacity*.62);return;
        }
        vec4 image=texture(tile,uv);
        vec3 rgb=image.rgb;
        float light=.48+.66*max(dot(n,normalize(vec3(-.68,.36,.75))),0.);
        rgb*=light*(kind<.5?1.42:.91);
        float rim=pow(1.-max(facing,0.),4.)*smoothstep(15000.,800000.,eye.z);
        rgb=mix(rgb,vec3(.23,.59,1.),rim*.88);
        vec2 e=min(uv,1.-uv);
        float alpha=kind<.5?1.:smoothstep(.001,.085,min(e.x,e.y))*opacity*image.a;
        frag=vec4(rgb,alpha);return;
    }
    vec3 rgb;
    if(kind<5.5)rgb=vec3(.49,.48,.45);
    else if(kind<7.){
        rgb=vec3(.55,.50,.45)*(.62+fract(kind));
        vec2 cell=uv/vec2(3.5,3.);
        float windowLight=step(.66,hash(floor(cell)+floor(pos.xy/50.)))*step(.24,fract(cell.x))*step(fract(cell.x),.67)*step(.38,fract(cell.y))*step(fract(cell.y),.78);
        rgb=mix(rgb,vec3(1.,.79,.45),windowLight*.83);
    }else if(kind<8.)rgb=mix(vec3(.47,.44,.42),vec3(.62,.34,.24),fract(kind)*1.8);
    else if(kind<9.){
        vec2 p=abs(uv);
        rgb=mix(vec3(.125,.37,.21),vec3(.16,.43,.25),step(.5,fract(uv.x/12.)));
        float line=max(boxLine(uv,field-.10),max(edge(uv.x),edge(length(uv)-9.15)));
        vec2 goal=vec2(field.x-p.x,p.y);
        line=max(line,max(boxLine(goal,vec2(16.5,20.16)),boxLine(goal,vec2(5.5,9.16))));
        line=max(line,edge(length(goal-vec2(11,0))-9.15)*step(16.5,goal.x));
        line=max(line,max(edge(length(field-p)-1.),1.-smoothstep(.10,.23,min(length(uv),length(goal-vec2(11,0))))));
        rgb=mix(rgb,vec3(.93,.94,.86),line);
    }else if(kind<10.){
        vec2 seat=floor(uv*vec2(650.,80.));float person=hash(seat);
        rgb=mix(uv.x>.64 && uv.x<.74?away:home,vec3(.73,.65,.56),person*.73)*(.42+.72*person);
        rgb*=kind<9.25?1.:.76;
        if(hash(seat+floor(progress*64.))>.99975)rgb=vec3(1.);
    }else if(kind<11.)rgb=vec3(.44,.46,.50)*(.8+.2*step(.14,fract(uv.x*4.)));
    else if(kind<12.){
        vec2 p=uv*2.-1.;float glow=exp(-dot(p,p)*5.);
        vec2 lamp=fract(uv*vec2(12.,6.))-.5;
        glow=max(glow,(1.-smoothstep(.14,.35,length(lamp)))*step(abs(p.x),.54)*step(abs(p.y),.26));
        if(glow<.015)discard;
        frag=vec4(1.,.94,.77,glow);return;
    }else if(kind<13.)rgb=vec3(.95);
    else if(kind<14.)rgb=mix(vec3(.38,.36,.35),vec3(.68,.65,.59),smoothstep(.12,.35,fract(pos.z*.34+atan(pos.y,pos.x))));
    else if(kind<15.)rgb=vec3(.69,.12,.10);
    else{
        vec2 cell=uv*vec2(38.,12.);
        vec2 grid=abs(fract(cell+.5)-.5)/max(fwidth(cell),vec2(.001));
        float net=(1.-smoothstep(.1,.9,min(grid.x,grid.y)))*.45;
        if(net<.04)discard;
        frag=vec4(.88,.9,.84,net*opacity);return;
    }
    float fog=1.-exp(-length(pos-eye)*.00035);
    frag=vec4(mix(rgb,vec3(.65,.62,.65),fog),opacity);
}
