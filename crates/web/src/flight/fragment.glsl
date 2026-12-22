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
const float PI=3.14159265;
float hash(vec2 p){return fract(sin(dot(mod(p,8192.),vec2(12.9898,78.233)))*43758.5453);}
float noise(vec2 p){vec2 i=floor(p),f=fract(p); f=f*f*(3.-2.*f);
return mix(mix(hash(i),hash(i+vec2(1,0)),f.x),mix(hash(i+vec2(0,1)),hash(i+1.),f.x),f.y);}
float edge(float d){float aa=max(fwidth(d),.035);return 1.-smoothstep(.07-aa,.07+aa,abs(d));}
float boxLine(vec2 p,vec2 b){vec2 d=abs(p)-b;return edge(length(max(d,0.))+min(max(d.x,d.y),0.));}
// Blue hour: warm at the horizon, deep blue overhead.
vec3 evening(float up){
    up=max(up,0.);
    return mix(mix(vec3(.66,.43,.37),vec3(.25,.27,.43),smoothstep(0.,.13,up)),vec3(.035,.065,.17),smoothstep(.06,.7,up));
}
void main(){
    if(pass==0){
        float dusk=1.-smoothstep(3000.,95000.,eye.z);
        vec3 ray=normalize(rays*vec3(uv*2.-1.,1.));
        vec3 sky=mix(vec3(.012,.025,.06),evening(ray.z),dusk);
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
        if(kind>1.5){
            // Night falls on the way down, and the ground lights up its surroundings.
            float night=1.-smoothstep(1500.,45000.,eye.z);
            float grey=dot(rgb,vec3(.3,.59,.11));
            vec3 dark=mix(vec3(grey),rgb,.55)*vec3(.30,.37,.55);
            dark+=vec3(1.,.84,.60)*(min(grey,.42)*.42+.045)*exp(-dot(pos.xy,pos.xy)/56000.);
            rgb=mix(rgb,mix(dark,vec3(.42,.34,.38),1.-exp(-length(pos-eye)*.000075)),night);
        }
        frag=vec4(rgb,alpha);return;
    }
    vec3 rgb;
    vec3 face=normalize(cross(dFdx(pos),dFdy(pos)));
    if(dot(face,eye-pos)<0.)face=-face;
    float lit=.42+.26*max(dot(face,normalize(vec3(-.5,.3,.8))),0.)+.18*face.z;
    float flood=exp(-dot(pos.xy,pos.xy)/42000.);
    if(kind<5.5){
        // Street lamps every thirty metres, blended into a glow when they get smaller than a pixel.
        float px=fwidth(uv.x);
        vec2 q=vec2((fract(uv.x/30.)-.5)*30.,(uv.y-.5)*9.);
        float lamp=mix(.13,exp(-dot(q,q)/9.)+.10,1.-smoothstep(4.,18.,px));
        rgb=vec3(.10,.105,.13)+vec3(1.,.67,.34)*lamp*.95;
    }else if(kind<7.){
        rgb=vec3(.20,.21,.27)*(.55+fract(kind));
        vec2 cell=uv/vec2(3.4,3.1); vec2 px=fwidth(cell); vec2 id=floor(cell),q=fract(cell);
        float seed=hash(id+floor(pos.xy/50.));
        float pane=smoothstep(.22,.26,q.x)*smoothstep(.70,.66,q.x)*smoothstep(.32,.36,q.y)*smoothstep(.80,.76,q.y);
        float on=mix(.075,step(.68,seed)*pane,1.-smoothstep(.35,1.1,max(px.x,px.y)));
        rgb=mix(rgb,mix(vec3(1.,.72,.40),vec3(.95,.88,.74),fract(seed*7.)),on*.9);
        rgb+=vec3(1.,.86,.62)*flood*.10;
    }else if(kind<8.)rgb=mix(vec3(.17,.18,.24),vec3(.25,.18,.18),fract(kind)*1.8)+vec3(1.,.86,.62)*flood*.09;
    else if(kind<9.){
        vec2 p=abs(uv);
        vec2 band=vec2(sin(uv.x*PI/5.5),sin(uv.y*PI/5.5)); band=clamp(band/max(fwidth(uv.x)*.6,.10),-1.,1.);
        rgb=mix(vec3(.155,.36,.13),vec3(.21,.45,.17),.5+.32*band.x+.18*band.y);
        float near=1.-smoothstep(.02,.4,fwidth(uv.x));
        rgb*=.93+.14*mix(.5,noise(uv*9.),near)+.07*noise(uv*.35);
        float line=max(boxLine(uv,field-.10),max(edge(uv.x),edge(length(uv)-9.15)));
        vec2 goal=vec2(field.x-p.x,p.y);
        line=max(line,max(boxLine(goal,vec2(16.5,20.16)),boxLine(goal,vec2(5.5,9.16))));
        line=max(line,edge(length(goal-vec2(11,0))-9.15)*step(16.5,goal.x));
        line=max(line,max(edge(length(field-p)-1.),1.-smoothstep(.10,.23,min(length(uv),length(goal-vec2(11,0))))));
        rgb=mix(rgb,vec3(.95,.97,.92),line*.93);
        rgb*=1.18-.16*dot(uv/field,uv/field);
    }else if(kind<10.){
        // One cell per seat. Once people are smaller than a pixel only their average remains, so nothing flickers.
        float part=fract(kind); bool curva=part>.2&&part<.5, guests=part>.5&&part<.7, coloured=part>.7;
        vec3 club=guests?away:home;
        club=mix(club,vec3(.86),step(dot(club,vec3(1)),.25)*.35);
        float share=curva?.62:guests?.58:.17, row=.82;
        vec2 cell=uv/vec2(.54,row), id=floor(cell), q=fract(cell), px=fwidth(cell);
        float near=1.-smoothstep(.30,.95,max(px.x,px.y));
        float a=hash(id),b=hash(id+91.7),c=hash(id+313.1);
        vec3 coat=c<.30?vec3(.07,.08,.11):c<.52?vec3(.17,.19,.25):c<.68?vec3(.34,.34,.37):c<.82?vec3(.72,.71,.69):c<.92?vec3(.38,.29,.21):vec3(.20,.29,.45);
        vec3 shirt=b<share?club*(.72+.45*c):coat;
        vec3 seat=coloured?.5+.42*cos(6.28*(a+vec3(0.,.33,.67))):vec3(.24,.26,.31);
        float hop=curva||guests?.10*abs(sin(progress*62.+a*6.3)):0.;
        float full=step(coloured?.30:.05,hash(id+57.3));
        float body=smoothstep(.40,.34,abs(q.x-.5))*smoothstep(.60+hop,.55+hop,q.y);
        float head=smoothstep(.20,.16,length((q-vec2(.5,.70+hop))*vec2(1.,1.35)));
        vec3 one=mix(vec3(.05,.052,.065),seat,smoothstep(.36,.32,abs(q.x-.5))*step(q.y,.42)*.8);
        one=mix(one,shirt,body*full); one=mix(one,mix(vec3(.62,.46,.37),vec3(.36,.25,.19),a*a),head*full);
        float group=noise(id/vec2(7.,4.));
        vec3 all=mix(vec3(.225,.225,.25),club*.74,share*(.55+.8*group))*(.78+.40*noise(id/vec2(2.3,1.7)));
        if(coloured)all=mix(all,seat*.8,.32*(1.-smoothstep(.9,3.,max(px.x,px.y))));
        rgb=mix(all,one,near);
        // Flags in the curva, stairs between the blocks.
        if(curva){float flag=smoothstep(.70,.75,noise(uv/vec2(3.4,2.4)+vec2(progress*9.,0.)));
            rgb=mix(rgb,mix(club,vec3(.93),step(.52,fract(uv.x/3.1+uv.y*.13)))*(.8+.3*noise(uv*1.4+progress*40.)),flag*.85);}
        float stair=smoothstep(.75,.45,abs(fract(uv.x/16.)-.5)*16.);
        rgb=mix(rgb,vec3(.36,.37,.40)*(.7+.3*mix(.5,step(.5,q.y),near)),stair*.75);
        float up=mod(uv.y,60.);
        rgb*=(.96-.012*min(up,34.))*(.90+.22*max(face.z,0.));
        if(hash(id+floor(progress*90.))>.99985)rgb=vec3(1.4);
    }else if(kind<11.){
        bool white=kind>10.4;
        float px=fwidth(uv.x), rib=mix(.5,smoothstep(.0,.12,abs(fract(uv.x/6.)-.5)-.38),1.-smoothstep(1.,4.,px));
        rgb=(white?vec3(.80,.82,.88):vec3(.33,.36,.43))*(lit+.12)*(1.-.22*rib);
        if(white)rgb+=vec3(1.,.93,.80)*.16*(1.-uv.y);
        else rgb+=vec3(.95,.90,.78)*.17*flood*smoothstep(.2,.8,mix(.5,abs(fract(uv.x/12.)*2.-1.),1.-smoothstep(3.,9.,px)));
    }else if(kind<12.){
        vec2 p=uv*2.-1.;float glow=exp(-dot(p,p)*7.)*.55;
        vec2 lamp=fract(uv*vec2(14.,8.))-.5;
        glow=max(glow,(1.-smoothstep(.12,.42,length(lamp)))*step(abs(p.x),.36)*step(abs(p.y),.15));
        if(glow<.012)discard;
        frag=vec4(1.,.97,.88,glow*opacity);return;
    }else if(kind<12.4)rgb=vec3(.90,.91,.94)*(lit+.18);
    else if(kind<13.){
        float lamp=mix(.35,smoothstep(.34,.24,abs(fract(uv.x/2.4)-.5)),1.-smoothstep(.8,2.4,fwidth(uv.x)));
        rgb=mix(vec3(.42,.44,.50),vec3(1.25,1.2,1.08),lamp*smoothstep(.05,.3,uv.y)*smoothstep(.95,.7,uv.y));
    }else if(kind<14.){
        // The ramps wind around each tower like a thread.
        float turn=fract((uv.y+uv.x*.055)/3.6), px=fwidth(uv.y/3.6);
        float gap=mix(.42,smoothstep(.50-px,.56+px,turn)*smoothstep(1.+px,.94-px,turn),1.-smoothstep(.3,.9,px));
        rgb=mix(vec3(.66,.63,.58)*(lit+.10),vec3(.13,.115,.12)+vec3(.30,.20,.10)*.5,gap);
    }else if(kind<15.){
        // The red girders are lattices, seen through between the bars.
        float s=.0; if(kind<14.4){float x=abs(fract(uv.x/9.)*2.-1.)*8.5;
            float bars=min(abs(uv.y-x)*.7,min(uv.y,8.5-uv.y)); float aa=fwidth(uv.y); s=smoothstep(.62+aa,.75+aa*2.,bars);}
        rgb=mix(vec3(.72,.075,.075)*(lit+.22),vec3(.15,.025,.035),s*.8);
    }else if(kind<16.){
        vec2 cell=uv*vec2(38.,12.);
        vec2 grid=abs(fract(cell+.5)-.5)/max(fwidth(cell),vec2(.001));
        float net=(1.-smoothstep(.1,.9,min(grid.x,grid.y)))*.45;
        if(net<.04)discard;
        frag=vec4(.88,.9,.84,net*opacity);return;
    }else if(kind<17.){
        float px=fwidth(uv.x); rgb=vec3(.46,.46,.49)*(lit+.06);
        if(kind>16.7){float fin=mix(.5,smoothstep(.30,.36,abs(fract(uv.x/2.2)-.5)),1.-smoothstep(.7,2.,px));
            rgb=mix(vec3(.74,.77,.84)*(lit+.12),vec3(.20,.22,.29),fin*.6);}
        else if(kind>16.4){
            // San Siro: the ramps climb along the whole outside.
            float y=(uv.y+uv.x*.05)/4.1,p2=fwidth(y),turn=fract(y);
            float gap=mix(.45,smoothstep(.45-p2,.5+p2,turn)*smoothstep(1.+p2,.95-p2,turn),1.-smoothstep(.3,.9,p2));
            rgb=mix(vec3(.63,.60,.56)*(lit+.08),vec3(.17,.125,.10),gap);
        }else{
            float pillar=mix(.55,smoothstep(.36,.30,abs(fract(uv.x/7.)-.5)),1.-smoothstep(2.,6.,px));
            float storey=mix(.5,smoothstep(.10,.16,fract(uv.y/4.4)),1.-smoothstep(.4,1.,fwidth(uv.y/4.4)));
            rgb=mix(rgb,vec3(.13,.13,.17)+vec3(1.,.70,.38)*(.30+.28*hash(floor(uv/vec2(7.,4.4)))),pillar*storey*.8);
        }
    }else if(kind<18.){
        if(kind>17.4)rgb=mix(vec3(.05,.05,.065),vec3(.85,.66,.42),.10+.16*mix(.5,step(.35,fract(uv.x/9.)),1.-smoothstep(3.,8.,fwidth(uv.x))));
        else{float truss=mix(.4,smoothstep(.40,.46,abs(fract(uv.x/8.)-.5)),1.-smoothstep(2.,6.,fwidth(uv.x)));
            rgb=mix(vec3(.13,.14,.18),vec3(.34,.35,.40),truss)*(1.15-.5*clamp(uv.y,0.,1.));}
    }else if(kind<19.){
        // Boards and the light band along the upper tiers.
        float panel=floor(uv.x/12.); vec3 tint=mod(panel,3.)<.5?home:mod(panel,3.)<1.5?vec3(.90,.92,.96):vec3(.04,.20,.52);
        float x=fract(uv.x/12.); float word=step(.28,x)*step(x,.72)*step(.28,uv.y)*step(uv.y,.74)*step(.32,fract(uv.x*1.15));
        vec3 ink=dot(tint,vec3(1))>1.8?vec3(.05,.11,.27):vec3(.95);
        rgb=kind<18.3?mix(tint,ink,mix(.25,word,1.-smoothstep(.15,.5,fwidth(uv.x))))*.98:vec3(.62,.64,.70)*(.55+.45*smoothstep(.2,.5,uv.y));
    }else if(kind<20.){
        rgb=(kind<19.4?vec3(.50,.135,.09):vec3(.55,.31,.23))*(lit+.10);
        float brick=fract(uv.y/4.); rgb*=.86+.14*smoothstep(.05,.10,brick);
        vec2 q=fract(uv/vec2(5.,4.)); rgb=mix(rgb,vec3(1.,.74,.42),step(.42,q.x)*step(q.x,.58)*step(.35,q.y)*step(q.y,.75)*.55);
    }else{
        rgb=mix(vec3(.17,.36,.15),vec3(.33,.20,.17),smoothstep(4.6,5.,uv.y));
        rgb=mix(rgb,vec3(.24,.25,.28),smoothstep(15.,15.5,uv.y));
    }
    float far=length(pos-eye);
    rgb=mix(rgb,vec3(.30,.27,.37),1.-exp(-far*.00022));
    frag=vec4(rgb,opacity);
}
