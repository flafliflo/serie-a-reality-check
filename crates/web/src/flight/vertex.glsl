#version 300 es
precision highp float;
layout(location=0) in vec3 position;
layout(location=1) in vec2 texcoord;
layout(location=2) in float material;
uniform mat4 vp;
uniform mat3 rays;
uniform int pass;
out vec3 pos;
out vec2 uv;
flat out float kind;
void main(){
    uv=texcoord; pos=position; kind=material;
    if(pass==0){
        vec2 p=vec2((gl_VertexID<<1)&2,gl_VertexID&2);
        uv=p; gl_Position=vec4(p*2.-1.,0.,1.);
    }else{
        if(pass==3) pos+=normalize(pos+vec3(0,0,6371000))*3300.;
        if(pass==2 && kind==11.) pos+=normalize(rays[0])*(uv.x-.5)*16.+normalize(rays[1])*(uv.y-.5)*10.;
        gl_Position=vp*vec4(pos,1.);
    }
}
