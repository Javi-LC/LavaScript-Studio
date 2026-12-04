package studio.lavascript;

import com.google.gson.JsonParser;
import org.junit.jupiter.api.Test;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import static org.junit.jupiter.api.Assertions.*;

class SceneTest {
    @Test void matchesRustV2GoldenSamplesWithoutMinecraftServer() throws Exception {
        var fixture=JsonParser.parseString(Files.readString(Path.of("examples/sampling-v2.json"))).getAsJsonObject();
        Scene scene=Scene.JSON.fromJson(fixture.get("project"),Scene.class);scene.validate();
        for(var sampleElement:fixture.getAsJsonArray("samples")) {
            var expected=sampleElement.getAsJsonObject();float time=expected.get("time").getAsFloat();var points=scene.sample(time);
            assertEquals(expected.get("count").getAsInt(),points.size(),"sample count at "+time);
            for(var pointElement:expected.getAsJsonArray("points")) {
                var point=pointElement.getAsJsonObject();var actual=points.get(point.get("index").getAsInt());var position=point.getAsJsonArray("position");
                assertEquals(position.get(0).getAsFloat(),actual.position().x,0.0003f);assertEquals(position.get(1).getAsFloat(),actual.position().y,0.0003f);assertEquals(position.get(2).getAsFloat(),actual.position().z,0.0003f);
                for(int i=0;i<3;i++)assertEquals(point.getAsJsonArray("color").get(i).getAsFloat(),actual.color()[i],0.00001f);
                assertEquals(point.get("size").getAsFloat(),actual.size(),0.00001f);
            }
        }
    }
    private Scene fixture() throws Exception {
        var wire=JsonParser.parseString(Files.readString(Path.of("examples/protocol-load.json"))).getAsJsonObject();
        assertEquals(1,wire.get("version").getAsInt());
        Scene scene=Scene.JSON.fromJson(wire.get("project"),Scene.class);scene.validate();return scene;
    }
    @Test void sharedRustFixtureSamplesDeterministically() throws Exception {
        Scene scene=fixture();
        assertEquals(61,scene.sample(1).size());assertEquals(scene.sample(1).get(7).position(),scene.sample(1).get(7).position());
        // Particle zero was born at t=0: x=2, base y=.5 + 2.5*1 - .5*.6*1².
        var oldest=scene.sample(1).getLast().position();assertEquals(2,oldest.x,0.00001);assertEquals(2.7,oldest.y,0.00001);
        assertTrue(scene.sample(12).isEmpty());assertTrue(scene.sample(-1).isEmpty());
    }
    @Test void invalidPatchCannotMutateOriginal() throws Exception {
        Scene scene=fixture();String before=Scene.JSON.toJson(scene);
        assertThrows(IllegalArgumentException.class,()->scene.apply(new Scene.Patch("bad",-1,List.of(),List.of())));
        assertEquals(before,Scene.JSON.toJson(scene));
        Scene next=scene.apply(new Scene.Patch("new",12,List.of(),List.of(1L)));
        assertEquals(0,next.objects.size());assertEquals(1,scene.objects.size());
    }
    @Test void validatesFiniteValuesDuplicateIdsAndKeyOrdering() throws Exception {
        Scene scene=fixture();scene.objects.getFirst().transform.position()[0]=Float.NaN;
        assertThrows(IllegalArgumentException.class,scene::validate);
        Scene duplicate=fixture();duplicate.objects.add(duplicate.objects.getFirst());assertThrows(IllegalArgumentException.class,duplicate::validate);
        Scene keys=fixture();var o=keys.objects.getFirst();o.keyframes=new ArrayList<>(List.of(new Scene.Key(2,o.transform,"linear"),new Scene.Key(1,o.transform,"smooth")));assertThrows(IllegalArgumentException.class,keys::validate);
    }
    @Test void enforcesRuntimeBudget() throws Exception {
        Scene scene=fixture();var e=scene.objects.getFirst().effect;scene.objects.getFirst().effect=new Scene.Emitter(e.shape(),e.radius(),500,10,e.speed(),e.gravity(),e.color(),e.size());
        scene.validate();assertEquals(Scene.MAX_PARTICLES_PER_TICK,scene.sample(5).size());
    }
    @Test void rejectsDuplicateTracksAndNonFiniteTangents() throws Exception {
        var fixture=JsonParser.parseString(Files.readString(Path.of("examples/sampling-v2.json"))).getAsJsonObject();
        Scene scene=Scene.JSON.fromJson(fixture.get("project"),Scene.class);var o=scene.objects.getFirst();o.property_tracks.add(o.property_tracks.getFirst());assertThrows(IllegalArgumentException.class,scene::validate);
        Scene invalid=Scene.JSON.fromJson(fixture.get("project"),Scene.class);var track=invalid.objects.getFirst().property_tracks.getFirst();
        invalid.objects.getFirst().property_tracks.set(0,new Scene.PropertyTrack(track.property(),List.of(new Scene.ScalarKey(0,1,"cubic",Float.NaN,0))));assertThrows(IllegalArgumentException.class,invalid::validate);
    }
    @Test void rejectsAmbiguousPatchWithoutMutatingLiveScene() throws Exception {
        Scene scene=fixture();String before=Scene.JSON.toJson(scene);
        assertThrows(IllegalArgumentException.class,()->scene.apply(new Scene.Patch("bad",12,List.of(scene.objects.getFirst()),List.of(1L))));
        assertEquals(before,Scene.JSON.toJson(scene));
    }
}
