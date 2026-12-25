precision highp float;
uniform vec2 res; uniform float lean, warm, moon, shift;
float hash(vec2 p){ return fract(sin(dot(p, vec2(41.3, 289.1))) * 43758.5453); }
float noise(vec2 p){ vec2 i = floor(p), f = fract(p); f = f*f*(3.-2.*f);
  return mix(mix(hash(i), hash(i+vec2(1,0)), f.x), mix(hash(i+vec2(0,1)), hash(i+vec2(1,1)), f.x), f.y); }
float bar(float x, float a, float b, float s){ return smoothstep(a-s, a+s, x) * (1. - smoothstep(b-s, b+s, x)); }
float glass(vec2 q){
  float soft = .006 + .022 * clamp(1. - q.y, 0., 1.);
  float cols = bar(q.x, .0, .235, soft) + bar(q.x, .265, .5, soft);
  float rows = bar(q.y, .0, .29, soft) + bar(q.y, .32, .61, soft) + bar(q.y, .64, .93, soft);
  return cols * rows;
}
float leaves(vec2 p){
  p = mat2(.8, -.6, .6, .8) * p; p += .06 * vec2(noise(p * 9.), noise(p * 9. + 31.));
  float n = noise(p * vec2(7., 19.)) * .55 + noise(p * vec2(15., 37.) + 7.) * .45;
  return smoothstep(.46, .7, n);
}
void main(){
  vec2 uv = gl_FragCoord.xy / res; float asp = res.x / res.y;
  vec2 p = vec2((uv.x - 1.) * asp, uv.y);
  vec2 q = vec2(p.x + .8 + lean * (uv.y - .5) + shift * .16, (uv.y - .06 + .22 * lean * p.x) / .98);
  q.x /= 1.25;
  vec2 lp = q + vec2(shift * .35, shift * .12);
  float shade = 1. - .6 * leaves(lp) * smoothstep(.25, .85, q.x * .9 + q.y * .75);
  float d = .0065;
  vec3 split = vec3(glass(q + vec2(d, 0.)), glass(q), glass(q - vec2(d, 0.))) * shade;
  vec3 wall = mix(vec3(.800, .872, .900), vec3(.735, .800, .880), moon);
  vec3 sun = mix(vec3(1., .992, .965), vec3(1., .905, .770), warm);
  sun = mix(sun, vec3(.925, .957, 1.), moon);
  vec3 col = mix(wall, sun, split);
  col += (hash(gl_FragCoord.xy) - .5) * .012;
  gl_FragColor = vec4(col, 1.);
}
