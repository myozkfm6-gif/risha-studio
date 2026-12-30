import torch,time,os,resource,json
from diffusers import StableDiffusionPipeline,LCMScheduler
torch.set_num_threads(2); os.chdir(os.path.dirname(os.path.abspath(__file__))); os.makedirs('out',exist_ok=True)
done=[n for n in range(6) if os.path.exists(f'out/lion{n+1}.png')]
if len(done)==6: raise SystemExit(0)
t=time.time()
p=StableDiffusionPipeline.from_pretrained('Lykon/dreamshaper-8',torch_dtype=torch.bfloat16,safety_checker=None)
p.scheduler=LCMScheduler.from_config(p.scheduler.config)
p.enable_attention_slicing(); p.vae.enable_tiling()
p.load_lora_weights('latent-consistency/lcm-lora-sdv1-5'); p.fuse_lora()
log={'load_seconds':round(time.time()-t),'images':[]}
STYLE='flat 2d vector cartoon, adult animation style, bold clean black outlines, solid flat colors, no shading'
ROOM='simple purple living room background, armchair, striped wall, soft spotlight'
WHO='original cartoon lion character, orange fur, round fluffy dark brown mane, small round ears'
NEG='photo, realistic, 3d, gradient, sketch, blurry, text, watermark, logo, extra limbs, deformed hands, two heads'
SCENES=['standing, grumpy half closed eyes, mouth open talking, hand on chest','standing, happy big smile, waving one hand',
 'surprised, wide eyes, both hands up','sitting on armchair, bored face, arms crossed','close-up portrait, angry eyebrows','laughing, eyes closed, holding a cup of tea']
for i,s in enumerate(SCENES):
    if i in done: continue
    t=time.time()
    im=p(prompt=f'{STYLE}, {WHO}, {s}, {ROOM}',negative_prompt=NEG,width=512,height=768,num_inference_steps=6,guidance_scale=1.6,
         generator=torch.Generator().manual_seed(100+i)).images[0]
    im.save(f'out/lion{i+1}.png'); log['images'].append(round(time.time()-t)); open(f'out/sec{i+1}','w').write(str(log['images'][-1]))
    log['peak_ram_gb']=round(resource.getrusage(resource.RUSAGE_SELF).ru_maxrss/1e6,1)
    log['cpu_cores_used']=len(os.sched_getaffinity(0))
    json.dump(log,open('out/log.json','w')); print(i+1,log,flush=True)
    break   # صورة وحدة لكل تشغيلة حتى يفرغ الرام
