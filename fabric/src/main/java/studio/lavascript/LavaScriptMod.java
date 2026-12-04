package studio.lavascript;

import com.google.gson.*;
import net.fabricmc.api.DedicatedServerModInitializer;
import net.fabricmc.fabric.api.event.lifecycle.v1.ServerLifecycleEvents;
import net.fabricmc.fabric.api.event.lifecycle.v1.ServerTickEvents;
import net.fabricmc.loader.api.FabricLoader;
import net.minecraft.particle.DustParticleEffect;
import net.minecraft.registry.RegistryKey;
import net.minecraft.registry.RegistryKeys;
import net.minecraft.server.MinecraftServer;
import net.minecraft.server.world.ServerWorld;
import net.minecraft.util.Identifier;
import org.java_websocket.WebSocket;
import org.java_websocket.drafts.Draft_6455;
import org.java_websocket.handshake.ClientHandshake;
import org.java_websocket.server.WebSocketServer;
import org.joml.Vector3f;
import org.slf4j.Logger;
import org.slf4j.LoggerFactory;
import java.net.*;
import java.nio.charset.StandardCharsets;
import java.nio.file.*;
import java.security.MessageDigest;
import java.security.SecureRandom;
import java.util.*;
import java.util.concurrent.*;

public final class LavaScriptMod implements DedicatedServerModInitializer {
    private static final Logger LOG=LoggerFactory.getLogger("LavaScript");
    private Bridge bridge;
    private Scene scene;
    private long revision=0;
    private boolean playing=false;
    private float time=0;
    private Vector3f origin=new Vector3f(0,80,0);
    private ServerWorld world;
    private WebSocket controller;
    private int ticks;
    private long sampledParticles, deliveredPackets;

    @Override public void onInitializeServer() {
        ServerLifecycleEvents.SERVER_STARTED.register(server->{
            try {
                Path config=FabricLoader.getInstance().getConfigDir().resolve("lavascript.json");
                if (!Files.exists(config)) {
                    byte[] secret=new byte[32];new SecureRandom().nextBytes(secret);
                    JsonObject defaults=new JsonObject();defaults.addProperty("port",9321);defaults.addProperty("token",Base64.getUrlEncoder().withoutPadding().encodeToString(secret));
                    Files.writeString(config,new GsonBuilder().setPrettyPrinting().create().toJson(defaults),StandardOpenOption.CREATE_NEW);
                }
                JsonObject settings=JsonParser.parseString(Files.readString(config)).getAsJsonObject();
                String token=settings.get("token").getAsString();int port=settings.get("port").getAsInt();
                Scene.require(token.length()>=32 && port>0 && port<=65535,"invalid bridge config");
                bridge=new Bridge(new InetSocketAddress(InetAddress.getLoopbackAddress(),port),token);bridge.setConnectionLostTimeout(5);bridge.setReuseAddr(true);bridge.start();
                LOG.info("LavaScript runtime ready; token stored in {} (never logged)",config);
            }catch(Exception e) {LOG.error("LavaScript bridge failed to start",e);}
        });
        ServerTickEvents.END_SERVER_TICK.register(this::tick);
        ServerLifecycleEvents.SERVER_STOPPING.register(server->{if(bridge!=null)try{bridge.stop(1000);}catch(InterruptedException e){Thread.currentThread().interrupt();}});
    }

    private void tick(MinecraftServer server) {
        if(bridge==null)return;
        if(controller!=null && !controller.isOpen()) {controller=null;playing=false;}
        long now=System.nanoTime();
        bridge.opened.forEach((socket,at)->{if(socket!=controller && now-at>TimeUnit.SECONDS.toNanos(5)) {socket.close(1008,"authentication timeout");bridge.opened.remove(socket);}});
        for(int i=0;i<32;i++) {Inbound input=bridge.queue.poll();if(input==null)break;if(input.socket.isOpen())handle(server,input);}
        if(playing && scene!=null && world!=null) {
            var particles=scene.sample(time);
            for(var p:particles) {
                Vector3f position=new Vector3f(p.position()).add(origin);
                var color=new Vector3f(p.color());
                sampledParticles++;
                deliveredPackets+=world.spawnParticles(new DustParticleEffect(color,Math.clamp(p.size()*8,0.1f,4f)),position.x,position.y,position.z,1,0,0,0,0);
            }
            if(ticks%20==0) LOG.debug("LavaScript tick time={} samples={}",time,particles.size());
            time+=0.05f;
            if(time>=scene.duration) {time=scene.duration;playing=false;}
        }
        if(++ticks%10==0 && controller!=null)transportState(controller,0);
    }

    private void handle(MinecraftServer server,Inbound input) {
        WebSocket socket=input.socket;long request=0;
        try {
            JsonObject msg=JsonParser.parseString(input.raw).getAsJsonObject();
            request=msg.get("request_id").getAsLong();
            Scene.require(msg.get("version").getAsInt()==1,"unsupported protocol version");
            String type=msg.get("type").getAsString();
            if(type.equals("hello")) {
                String token=msg.get("token").getAsString();
                boolean authenticated=MessageDigest.isEqual(token.getBytes(StandardCharsets.UTF_8),bridge.token.getBytes(StandardCharsets.UTF_8));
                if(!authenticated || controller!=null && controller!=socket) {error(socket,request,"unauthorized","invalid token or controller busy");socket.close(1008,"unauthorized");return;}
                controller=socket;
                JsonObject welcome=base(request,"welcome");welcome.addProperty("revision",revision);welcome.addProperty("minecraft","1.21.1");welcome.add("capabilities",Scene.JSON.toJsonTree(List.of("scene.patch.v1","transport.v1","particles.dust.v1","scene.format.v2","animation.scalar.v1")));send(socket,welcome);return;
            }
            Scene.require(socket==controller,"authentication required");
            switch(type) {
                case "load"->{Scene next=Scene.JSON.fromJson(msg.get("project"),Scene.class);next.validate();scene=next;playing=false;time=0;revision++;ack(socket,request);}
                case "patch"->{Scene.require(scene!=null,"load project first");Scene.require(msg.get("base_revision").getAsLong()==revision,"revision conflict; reconnect to resync");scene=scene.apply(Scene.JSON.fromJson(msg.get("patch"),Scene.Patch.class));time=Math.min(time,scene.duration);revision++;ack(socket,request);}
                case "transport"->{
                    String action=msg.get("action").getAsString();
                    switch(action) {
                        case "play"->{
                            Scene.require(scene!=null,"load project first");float from=msg.get("time").getAsFloat();Scene.require(Scene.bounded(from,0,scene.duration),"invalid time");
                            float[] xyz=Scene.JSON.fromJson(msg.get("origin"),float[].class);Scene.require(xyz!=null && xyz.length==3,"invalid origin");for(float f:xyz)Scene.require(Scene.bounded(f,-29000000,29000000),"invalid origin");
                            Identifier dimension=Identifier.tryParse(msg.get("dimension").getAsString());Scene.require(dimension!=null,"invalid dimension");ServerWorld target=server.getWorld(RegistryKey.of(RegistryKeys.WORLD,dimension));Scene.require(target!=null,"dimension unavailable");
                            origin=new Vector3f(xyz);world=target;time=from;playing=true;sampledParticles=0;deliveredPackets=0;
                            LOG.info("LavaScript playback started at {} in {} (revision {})",time,dimension,revision);
                        }
                        case "pause"->playing=false;
                        case "stop"->{playing=false;time=0;}
                        default->throw new IllegalArgumentException("unknown transport action");
                    }
                    transportState(socket,request);
                }
                default->throw new IllegalArgumentException("unsupported message type");
            }
        }catch(Exception e) {error(socket,request,"invalid_request",e instanceof IllegalArgumentException?String.valueOf(e.getMessage()):"malformed message");}
    }
    private static JsonObject base(long id,String type) {JsonObject o=new JsonObject();o.addProperty("version",1);o.addProperty("request_id",id);o.addProperty("type",type);return o;}
    private void ack(WebSocket socket,long id) {JsonObject o=base(id,"ack");o.addProperty("revision",revision);send(socket,o);}
    private void transportState(WebSocket socket,long id) {JsonObject o=base(id,"transport_state");o.addProperty("playing",playing);o.addProperty("time",time);o.addProperty("sampled_particles",sampledParticles);o.addProperty("delivered_packets",deliveredPackets);send(socket,o);}
    private static void error(WebSocket socket,long id,String code,String message) {JsonObject o=base(id,"error");o.addProperty("code",code);o.addProperty("message",message);send(socket,o);}
    private static void send(WebSocket socket,JsonObject message) {if(socket.isOpen())socket.send(message.toString());}
    private record Inbound(WebSocket socket,String raw) {}

    private static final class Bridge extends WebSocketServer {
        final String token;
        final ArrayBlockingQueue<Inbound> queue=new ArrayBlockingQueue<>(128);
        final ConcurrentHashMap<WebSocket,Long> opened=new ConcurrentHashMap<>();
        Bridge(InetSocketAddress address,String token) {super(address,1,List.of(new Draft_6455(List.of(),2*1024*1024)));this.token=token;}
        @Override public void onOpen(WebSocket socket,ClientHandshake handshake) {if(opened.size()>=8){socket.close(1013,"connection limit");return;}opened.put(socket,System.nanoTime());}
        @Override public void onClose(WebSocket socket,int code,String reason,boolean remote) {opened.remove(socket);}
        @Override public void onMessage(WebSocket socket,String text) {if(text.length()>2*1024*1024 || !queue.offer(new Inbound(socket,text)))socket.close(1009,"message or queue limit");}
        @Override public void onMessage(WebSocket socket,java.nio.ByteBuffer bytes) {socket.close(1003,"JSON text only");}
        @Override public void onError(WebSocket socket,Exception e) {LOG.warn("LavaScript WebSocket transport error: {}",e.getClass().getSimpleName());}
        @Override public void onStart() {LOG.info("LavaScript WebSocket listening on {}",getAddress());}
    }
}
