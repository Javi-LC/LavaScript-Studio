package studio.lavascript;

import com.google.gson.Gson;
import org.joml.Quaternionf;
import org.joml.Vector3f;
import java.util.*;

/** Wire model independent from Minecraft classes. Validated before replacing live state. */
public final class Scene {
    public int format_version;
    public String name;
    public float duration;
    public List<EmitterObject> objects;
    public static final Gson JSON = new Gson();
    public static final int MAX_PARTICLES_PER_TICK = 512;

    public static final class EmitterObject {
        public long id; public String name; public boolean enabled;
        public Transform transform; public Clip clip; public Emitter effect; public List<Key> keyframes;
        public List<PropertyTrack> property_tracks = new ArrayList<>(); public String group=""; public boolean locked;
    }
    public record Transform(float[] position, float[] rotation, float[] scale) {}
    public record Clip(float start, float duration) {}
    public record Key(float time, Transform transform, String interpolation) {}
    public record Emitter(String shape, float radius, float rate, float lifetime, float speed, float gravity, float[] color, float size) {}
    public record ScalarKey(float time,float value,String interpolation,float tangent_in,float tangent_out) {}
    public record PropertyTrack(String property,List<ScalarKey> keys) {}
    public record Patch(String name, float duration, List<EmitterObject> upsert, List<Long> remove) {}
    public record Particle(Vector3f position, float[] color, float size) {}
    private record Pose(Vector3f position, Quaternionf rotation, Vector3f scale) {}

    public void validate() {
        require(format_version == 1 || format_version == 2, "unsupported project version");
        require(name != null && name.getBytes(java.nio.charset.StandardCharsets.UTF_8).length <= 256 && bounded(duration, 0.1f, 3600), "invalid project metadata");
        require(objects != null && objects.size() <= 128, "object limit exceeded");
        Set<Long> ids = new HashSet<>();
        for (var o : objects) {
            require(o != null && o.id > 0 && o.id <= 9007199254740991L && ids.add(o.id) && o.name != null && o.name.getBytes(java.nio.charset.StandardCharsets.UTF_8).length <= 256, "invalid object identity");
            validateTransform(o.transform);
            require(o.clip != null && bounded(o.clip.start, 0, duration) && bounded(o.clip.duration, 0.05f, duration) && o.clip.start + o.clip.duration <= duration + 0.001f, "invalid clip");
            require(o.group!=null && o.group.getBytes(java.nio.charset.StandardCharsets.UTF_8).length<=128 && o.property_tracks!=null && o.property_tracks.size()<=7,"invalid collections or tracks");
            Set<String> properties=new HashSet<>();
            for(var track:o.property_tracks) {
                require(track!=null && track.property!=null && properties.add(track.property) && track.keys!=null && !track.keys.isEmpty() && track.keys.size()<=1024,"invalid property track");
                float[] bounds=propertyBounds(track.property);float previousKey=-1;
                for(var key:track.keys) {require(key!=null && bounded(key.time,0,o.clip.duration) && key.time>previousKey && bounded(key.value,bounds[0],bounds[1]) && key.interpolation!=null && Set.of("linear","smooth","step","cubic").contains(key.interpolation) && bounded(key.tangent_in,-10000,10000) && bounded(key.tangent_out,-10000,10000),"invalid scalar key");previousKey=key.time;}
            }
            var e = o.effect;
            require(e != null && Set.of("point", "ring", "line", "box", "sphere", "cone").contains(e.shape), "invalid emitter shape");
            require(bounded(e.radius,0,128) && bounded(e.rate,1,500) && bounded(e.lifetime,0.05f,10) && bounded(e.speed,-30,30) && bounded(e.gravity,-30,30) && bounded(e.size,0.01f,1), "invalid emitter parameters");
            vector(e.color,0,1);
            require(o.keyframes != null && o.keyframes.size() <= 1024, "keyframe limit exceeded");
            float previous = -1;
            for (var k : o.keyframes) {
                require(k != null && bounded(k.time,0,o.clip.duration) && k.time > previous && Set.of("linear","smooth","step").contains(k.interpolation), "invalid keyframe");
                validateTransform(k.transform); previous = k.time;
            }
        }
    }

    public Scene apply(Patch patch) {
        require(patch != null && patch.upsert != null && patch.remove != null && patch.upsert.size() <= 128 && patch.remove.size() <= 128, "invalid patch");
        Scene next = JSON.fromJson(JSON.toJson(this), Scene.class);
        next.name = patch.name; next.duration = patch.duration;
        next.objects.removeIf(o -> patch.remove.contains(o.id));
        Set<Long> upserts = new HashSet<>();
        require(new HashSet<>(patch.remove).size()==patch.remove.size(),"duplicate removal");
        for (var o : patch.upsert) {
            require(o != null && upserts.add(o.id) && !patch.remove.contains(o.id), "duplicate or conflicting upsert");
            int index = -1; for (int i=0;i<next.objects.size();i++) if (next.objects.get(i).id==o.id) {index=i;break;}
            if (index>=0) next.objects.set(index,o); else next.objects.add(o);
        }
        next.validate(); return next;
    }

    /** Samples active particles; native dust rendering remains approximate. */
    public List<Particle> sample(float time) {
        List<Particle> out=new ArrayList<>();
        if(!Float.isFinite(time) || time<0 || time>=duration) return out;
        for(var o:objects) {
            float local=time-o.clip.start;
            if(!o.enabled || local<0 || local>=o.clip.duration+o.effect.lifetime) continue;
            var current=evaluateEmitter(o,local);float rate=o.effect.rate;
            int first=(int)Math.ceil(Math.max(0,local-o.effect.lifetime)*rate),last=Math.min((int)Math.floor(local*rate),(int)Math.ceil(o.clip.duration*rate)-1);
            for(int i=last;i>=first;i--) {
                if(out.size()>=MAX_PARTICLES_PER_TICK) return out;
                float born=i/rate,age=local-born;var e=evaluateEmitter(o,born);
                float f=i*0.618034f;f-=(float)Math.floor(f);float angle=i*2.3999631f;
                Vector3f p=switch(e.shape) {
                    case "point"->new Vector3f();
                    case "ring"->new Vector3f((float)Math.cos(angle),0,(float)Math.sin(angle)).mul(e.radius);
                    case "line"->new Vector3f((f*2-1)*e.radius,0,0);
                    case "box"->new Vector3f(f*2-1,(i*37%101)/50f-1,(i*53%103)/51f-1).mul(e.radius);
                    case "sphere"->{float y=f*2-1,r=(float)Math.sqrt(1-y*y);yield new Vector3f((float)Math.cos(angle)*r,y,(float)Math.sin(angle)*r).mul(e.radius);}
                    case "cone"->{float h=(i*37%101)/100f;yield new Vector3f((float)Math.cos(angle)*h,h,(float)Math.sin(angle)*h).mul(e.radius);}
                    default->throw new IllegalStateException("validated shape");
                };
                Pose pose=evaluate(o,born);p.mul(pose.scale);pose.rotation.transform(p);p.add(pose.position);p.y+=e.speed*age-0.5f*e.gravity*age*age;
                out.add(new Particle(p,current.color,current.size));
            }
        }
        return out;
    }
    private static float[] propertyBounds(String property) {
        return switch(property) {case "radius"->new float[]{0,128};case "speed","gravity"->new float[]{-30,30};case "size"->new float[]{0.01f,1};case "red","green","blue"->new float[]{0,1};default->throw new IllegalArgumentException("unknown animated property");};
    }
    public static float scalar(PropertyTrack track,float time) {
        var keys=track.keys;int low=0,high=keys.size();while(low<high){int mid=(low+high)>>>1;if(keys.get(mid).time<=time)low=mid+1;else high=mid;}
        float value;
        if(low==0)value=keys.getFirst().value;else if(low==keys.size())value=keys.getLast().value;else {
            var a=keys.get(low-1);var b=keys.get(low);float dt=b.time-a.time,u=(time-a.time)/dt,u2=u*u,u3=u2*u;
            value=switch(a.interpolation) {case "step"->a.value;case "smooth"->a.value+(b.value-a.value)*u*u*(3-2*u);case "cubic"->(2*u3-3*u2+1)*a.value+(u3-2*u2+u)*dt*a.tangent_out+(-2*u3+3*u2)*b.value+(u3-u2)*dt*b.tangent_in;default->a.value+(b.value-a.value)*u;};
        }
        var bounds=propertyBounds(track.property);return Math.clamp(value,bounds[0],bounds[1]);
    }
    private static Emitter evaluateEmitter(EmitterObject o,float time) {
        var e=o.effect;float radius=e.radius,speed=e.speed,gravity=e.gravity,size=e.size;float[] color=e.color.clone();
        for(var track:o.property_tracks) {float value=scalar(track,time);switch(track.property) {case "radius"->radius=value;case "speed"->speed=value;case "gravity"->gravity=value;case "size"->size=value;case "red"->color[0]=value;case "green"->color[1]=value;case "blue"->color[2]=value;default->throw new IllegalStateException("validated property");}}
        return new Emitter(e.shape,radius,e.rate,e.lifetime,speed,gravity,color,size);
    }

    private static Pose evaluate(EmitterObject o,float t) {
        if (o.keyframes.isEmpty()) return pose(o.transform);
        if (t<=o.keyframes.getFirst().time) return pose(o.keyframes.getFirst().transform);
        int low=0,high=o.keyframes.size();while(low<high){int mid=(low+high)>>>1;if(o.keyframes.get(mid).time<=t)low=mid+1;else high=mid;}
        if(low<o.keyframes.size()) {
            Key a=o.keyframes.get(low-1),b=o.keyframes.get(low);float u=(t-a.time)/(b.time-a.time);
            u=switch(a.interpolation) {case "step"->0;case "smooth"->u*u*(3-2*u);default->u;};Pose pa=pose(a.transform),pb=pose(b.transform);
            return new Pose(pa.position.lerp(pb.position,u),pa.rotation.slerp(pb.rotation,u),pa.scale.lerp(pb.scale,u));
        }
        return pose(o.keyframes.getLast().transform);
    }
    private static Pose pose(Transform t) {return new Pose(new Vector3f(t.position),new Quaternionf().rotationXYZ((float)Math.toRadians(t.rotation[0]),(float)Math.toRadians(t.rotation[1]),(float)Math.toRadians(t.rotation[2])),new Vector3f(t.scale));}
    private static void validateTransform(Transform t) {require(t!=null,"missing transform");vector(t.position,-30000000,30000000);vector(t.rotation,-36000,36000);vector(t.scale,0.01f,100);}
    private static void vector(float[] v,float min,float max) {require(v!=null && v.length==3,"invalid vector");for(float f:v) require(bounded(f,min,max),"vector out of range");}
    static boolean bounded(float f,float min,float max) {return Float.isFinite(f)&&f>=min&&f<=max;}
    static void require(boolean valid,String message) {if(!valid) throw new IllegalArgumentException(message);}
}
