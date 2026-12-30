import torch,time,os,resource,json
from diffusers import StableDiffusionPipeline,LCMScheduler
torch.set_num_threads(2); os.chdir(os.path.dirname(os.path.abspath(__file__))); os.makedirs('out',exist_ok=True)
done=[n for n in range(4) if os.path.exists(f'out/v2_{n+1}.png')]
if len(done)==4: raise SystemExit(0)
t=time.time()
p=StableDiffusionPipeline.from_pretrained('Lykon/dreamshaper-8',torch_dtype=torch.bfloat16,safety_checker=None)
p.scheduler=LCMScheduler.from_config(p.scheduler.config)
p.enable_attention_slicing(); p.vae.enable_tiling()
p.load_lora_weights('latent-consistency/lcm-lora-sdv1-5'); p.fuse_lora()
log={'load_seconds':round(time.time()-t),'images':[]}
STYLE='(simple 2d cartoon:1.4), (flat colors:1.4), (thick black outlines:1.3), western tv animation style, funny cartoon mascot, simple shapes, big cartoon eyes'
ROOM='flat purple room background, simple sofa'
WHO='cute goofy cartoon lion, orange body, big round brown cloud-shaped mane, short round muzzle, thin arms'
NEG='realistic, photo, detailed fur, whiskers, painting, shading, gradient, 3d, anime, text, watermark, extra limbs, deformed'
SCENES=['standing, grumpy half closed eyes, mouth open talking, hand on chest','standing, happy big smile, waving one hand',
 'surprised, wide eyes, both hands up','sitting on armchair, bored face, arms crossed','close-up portrait, angry eyebrows','laughing, eyes closed, holding a cup of tea']
for i,s in enumerate(SCENES[:4]):
    if i in done: continue
    t=time.time()
    im=p(prompt=f'{STYLE}, {WHO}, {s}, {ROOM}',negative_prompt=NEG,width=512,height=640,num_inference_steps=6,guidance_scale=2.0,
         generator=torch.Generator().manual_seed(100+i)).images[0]
    im.save(f'out/v2_{i+1}.png'); log['images'].append(round(time.time()-t)); open(f'out/v2sec{i+1}','w').write(str(log['images'][-1]))
    log['peak_ram_gb']=round(resource.getrusage(resource.RUSAGE_SELF).ru_maxrss/1e6,1)
    log['cpu_cores_used']=len(os.sched_getaffinity(0))
    json.dump(log,open('out/log.json','w')); print(i+1,log,flush=True)
    break   # صورة وحدة لكل تشغيلة حتى يفرغ الرام
