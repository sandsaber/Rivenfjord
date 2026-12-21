// Standalone Android spectator and trigger client. No Activity, window,
// capture permissions or device display. Only the EGL pbuffer is read.
import static android.opengl.EGL14.*;
import static android.opengl.GLES20.*;
import android.graphics.Bitmap;
import android.opengl.EGLConfig;
import android.opengl.EGLContext;
import android.opengl.EGLDisplay;
import android.opengl.EGLSurface;
import android.opengl.Matrix;
import java.io.*;
import java.net.Socket;
import java.nio.*;
import java.nio.channels.FileChannel;
import java.util.*;
import org.json.*;

public final class Castle {
    static final int WIDTH = 800, HEIGHT = 900;
    static final ByteOrder LE = ByteOrder.LITTLE_ENDIAN;
    private static void require(boolean valid, String message) {
        if (!valid) throw new IllegalStateException(message);
    }

    private static void init() {
        EGLDisplay display = eglGetDisplay(EGL_DEFAULT_DISPLAY);
        int[] n = new int[2];
        require(eglInitialize(display,n,0,n,1),"EGL initialization");
        int[] attr = {EGL_SURFACE_TYPE,EGL_PBUFFER_BIT,EGL_RENDERABLE_TYPE,EGL_OPENGL_ES2_BIT,
                EGL_RED_SIZE,8,EGL_GREEN_SIZE,8,EGL_BLUE_SIZE,8,EGL_DEPTH_SIZE,16,EGL_NONE};
        EGLConfig[] configs = new EGLConfig[1];
        require(eglChooseConfig(display,attr,0,configs,0,1,n,0) && n[0]>0,"EGL config");
        EGLContext context = eglCreateContext(display,configs[0],EGL_NO_CONTEXT,
                new int[]{EGL_CONTEXT_CLIENT_VERSION,2,EGL_NONE},0);
        EGLSurface target = eglCreatePbufferSurface(display,configs[0],
                new int[]{EGL_WIDTH,WIDTH,EGL_HEIGHT,HEIGHT,EGL_NONE},0);
        require(eglMakeCurrent(display,target,target,context),"EGL pbuffer");
        glViewport(0,0,WIDTH,HEIGHT);
        System.out.println("GPU "+glGetString(GL_RENDERER)+" "+WIDTH+"x"+HEIGHT);
    }

    private static int program(String vertex, String fragment) {
        int p = glCreateProgram();
        int[] ok = new int[1];
        for (int type : new int[]{GL_VERTEX_SHADER, GL_FRAGMENT_SHADER}) {
            int shader = glCreateShader(type);
            glShaderSource(shader,type == GL_VERTEX_SHADER ? vertex : fragment);
            glCompileShader(shader);
            glGetShaderiv(shader,GL_COMPILE_STATUS,ok,0);
            require(ok[0]!=0,glGetShaderInfoLog(shader));
            glAttachShader(p,shader);
            glDeleteShader(shader);
        }
        glBindAttribLocation(p,0,"point");
        glBindAttribLocation(p,1,"normal");
        glBindAttribLocation(p,2,"tint");
        glLinkProgram(p);
        glGetProgramiv(p,GL_LINK_STATUS,ok,0);
        require(ok[0]!=0,glGetProgramInfoLog(p));
        return p;
    }

    private static int texture(ByteBuffer in) {
        int w=in.getInt(), h=in.getInt();
        require(w==1920 && h==1080,"expected 1080p art");
        int[] id=new int[1];
        glGenTextures(1,id,0);
        glBindTexture(GL_TEXTURE_2D,id[0]);
        glTexParameteri(GL_TEXTURE_2D,GL_TEXTURE_MIN_FILTER,GL_LINEAR);
        glTexParameteri(GL_TEXTURE_2D,GL_TEXTURE_MAG_FILTER,GL_LINEAR);
        glTexImage2D(GL_TEXTURE_2D,0,GL_RGBA,w,h,0,GL_RGBA,GL_UNSIGNED_BYTE,in);
        in.position(in.position()+4*w*h);
        return id[0];
    }

    static final class Part {
        int vbo, count, host;
        float[] local;
        Part(ByteBuffer in) {
            count=in.getInt();
            int[] id=new int[1];
            glGenBuffers(1,id,0);
            vbo=id[0];
            glBindBuffer(GL_ARRAY_BUFFER,vbo);
            glBufferData(GL_ARRAY_BUFFER,36*count,in,GL_STATIC_DRAW);
            in.position(in.position()+36*count);
        }
    }

    private final Map<Integer,Part> parts = new TreeMap<>();
    private final Map<Integer,Integer> owners = new TreeMap<>();
    private final int[] cuts, plates;
    private final float[][] views;
    private final int atlas, scene, flat, model;
    private final FloatBuffer strip = ByteBuffer.allocateDirect(32).order(LE).asFloatBuffer();
    private final ByteBuffer pixels = ByteBuffer.allocateDirect(WIDTH*HEIGHT*4);
    private final Bitmap image = Bitmap.createBitmap(WIDTH,HEIGHT,Bitmap.Config.ARGB_8888);
    private final ByteArrayOutputStream jpeg = new ByteArrayOutputStream();
    private final long visual;
    private long epoch;
    private int accepted;

    Castle(ByteBuffer in) {
        scene=program(
          "attribute vec3 point,normal,tint; uniform mat4 world,vp; varying vec3 color;"+
          "void main(){ vec4 pos=world*vec4(point,1.); gl_Position=vp*pos; gl_Position.xy*=vec2(2.,-1.);"+
          "vec3 n=normalize(mat3(world)*normal); float l=max(0.,dot(n,normalize(vec3(.74,.92,.47))));"+
          "vec3 light=vec3(.69,.73,.81)+l*vec3(.63,.55,.42);"+
          "color=mix(tint*light,vec3(.17,.70,.79),.85*smoothstep(-.2,2.,-pos.y));}",
          "precision mediump float; varying vec3 color; void main(){gl_FragColor=vec4(color,1.);}");
        model=glGetUniformLocation(scene,"world");
        flat=program(
          "attribute vec2 point; uniform vec4 rect,uv; varying vec2 coord; void main(){"+
          "gl_Position=vec4((rect.xy+point*rect.zw)*2.-1.,0.,1.); coord=uv.xy+point*uv.zw;}",
          "precision mediump float; uniform sampler2D tex; uniform vec4 ink; varying vec2 coord;"+
          "void main(){vec4 c=texture2D(tex,coord); gl_FragColor=ink.a<0.?c:(ink.a==0.?vec4(ink.rgb,c.r):ink);}");
        strip.put(new float[]{0,0,1,0,0,1,1,1}).rewind();
        visual=Integer.toUnsignedLong(in.getInt());
        for (int n=in.getInt(); n>0; n--) parts.put(in.getInt(),new Part(in));
        cuts=new int[in.getInt()];
        plates=new int[cuts.length];
        views=new float[cuts.length][16];
        for (int i=0;i<cuts.length;i++) {
            cuts[i]=in.getInt();
            for(int j=0;j<16;j++) views[i][j]=in.getFloat();
            plates[i]=texture(in);
        }
        atlas=texture(in);
        require(!in.hasRemaining() && glGetError()==GL_NO_ERROR,"asset upload");
    }

    private void panel(float x,float y,float w,float h,float u,float v,float tw,float th,float kind) {
        glUniform4f(glGetUniformLocation(flat,"rect"),x/960,y/1080,w/960,h/1080);
        glUniform4f(glGetUniformLocation(flat,"uv"),u/1920,v/1080,tw/1920,th/1080);
        if (kind==2) glUniform4f(glGetUniformLocation(flat,"ink"),.52f,.96f,.86f,1);
        else if (kind>0) glUniform4f(glGetUniformLocation(flat,"ink"),.05f,.13f,.17f,.96f);
        else glUniform4f(glGetUniformLocation(flat,"ink"),.52f,.96f,.86f,kind);
        glDrawArrays(GL_TRIANGLE_STRIP,0,4);
    }

    private void overlay(int tex) {
        glDisable(GL_DEPTH_TEST);
        glBindBuffer(GL_ARRAY_BUFFER,0);
        glUseProgram(flat);
        glBindTexture(GL_TEXTURE_2D,tex);
        glEnableVertexAttribArray(0);
        glVertexAttribPointer(0,2,GL_FLOAT,false,0,strip);
    }

    private void draw(Map<Integer,float[]> poses,int tick,OutputStream output) throws IOException {
        int view=0;
        while(view+1<cuts.length && cuts[view+1]<=tick) view++;
        glClear(GL_COLOR_BUFFER_BIT|GL_DEPTH_BUFFER_BIT);
        overlay(plates[view]);
        panel(0,0,960,1080,480,0,960,1080,-1);
        glEnable(GL_DEPTH_TEST);
        glUseProgram(scene);
        glUniformMatrix4fv(glGetUniformLocation(scene,"vp"),1,false,views[view],0);
        glEnableVertexAttribArray(1);
        glEnableVertexAttribArray(2);
        float[] world=new float[16];
        for (Part p:parts.values()) {
            Matrix.multiplyMM(world,0,poses.get(p.host),0,p.local,0);
            glUniformMatrix4fv(model,1,false,world,0);
            glBindBuffer(GL_ARRAY_BUFFER,p.vbo);
            for (int j=0;j<3;j++) glVertexAttribPointer(j,3,GL_FLOAT,false,36,j*12);
            glDrawArrays(GL_TRIANGLES,0,p.count);
        }
        glDisableVertexAttribArray(1);
        glDisableVertexAttribArray(2);
        overlay(atlas);
        glEnable(GL_BLEND);
        glBlendFunc(GL_SRC_ALPHA,GL_ONE_MINUS_SRC_ALPHA);
        panel(40,40,880,76,0,0,1,1,1);
        panel(40,963,880,76,0,0,1,1,1);
        panel(65,46,502,64,0,70,502,64,0);
        panel(655,46,112,64,0,192,112,64,0);
        for (int j=0, t=tick;j<3;j++,t/=10) panel(844-j*30,48,55,59,(t%10)*64,0,64,64,0);
        panel(65,970,400,64,0,128,400,64,0);
        panel(480,997,395*tick/780f,7,0,0,1,1,2);
        glDisable(GL_BLEND);
        pixels.rewind();
        glReadPixels(0,0,WIDTH,HEIGHT,GL_RGBA,GL_UNSIGNED_BYTE,pixels);
        require(glGetError()==GL_NO_ERROR,"frame readback");
        pixels.rewind();
        image.copyPixelsFromBuffer(pixels);
        jpeg.reset();
        require(image.compress(Bitmap.CompressFormat.JPEG,92,jpeg),"JPEG");
        output.write(ByteBuffer.allocate(8).order(LE).putInt(jpeg.size()).putInt(tick).array());
        jpeg.writeTo(output);
        output.flush();
    }

    private static float[] pose(JSONObject data,String field) throws JSONException {
        JSONArray v=data.getJSONArray(field), r=data.getJSONArray("rotation");
        float x=(float)r.getDouble(0), y=(float)r.getDouble(1), z=(float)r.getDouble(2), w=(float)r.getDouble(3);
        require(Math.abs(x*x+y*y+z*z+w*w-1)<.001,"rotation");
        return new float[]{1-2*(y*y+z*z),2*(x*y+z*w),2*(x*z-y*w),0,
            2*(x*y-z*w),1-2*(x*x+z*z),2*(y*z+x*w),0,
            2*(x*z+y*w),2*(y*z-x*w),1-2*(x*x+y*y),0,
            (float)v.getDouble(0),(float)v.getDouble(1),(float)v.getDouble(2),1};
    }

    private void welcome(JSONObject msg) throws JSONException, IOException {
        Map<Integer,float[]> initial=new HashMap<>();
        require(owners.isEmpty() && msg.getLong("visual_crc")==visual,"district mismatch");
        epoch=msg.getLong("epoch");
        JSONArray groups=msg.getJSONArray("owners");
        for (int i=0;i<groups.length();i++) {
            JSONObject group=groups.getJSONObject(i), key=group.getJSONObject("key");
            int id=key.getInt("id");
            require(owners.put(id,key.getInt("generation"))==null,"duplicate host");
            initial.put(id,pose(group,"position"));
            JSONArray members=group.getJSONArray("members");
            for (int j=0;j<members.length();j++) {
                JSONObject m=members.getJSONObject(j);
                Part p=parts.get(m.getInt("id"));
                require(p!=null && p.local==null && m.getInt("generation")>0,"invalid member");
                p.local=pose(m,"offset");
                p.host=id;
            }
        }
        for (Part p:parts.values()) require(p.local!=null,"missing owner");
        // Warm the graphics driver before the live clock starts.
        draw(initial,0,new ByteArrayOutputStream());
        System.out.println("JOIN epoch="+epoch+" bodies="+owners.size()+" parts="+parts.size());
    }

    private static int crc(String line) {
        int value=-1, end=line.lastIndexOf(']');
        for(int i=line.indexOf('[');i<=end;i++) {
            value ^= line.charAt(i);
            for(int j=0;j<8;j++) value=(value>>>1)^((value&1)==0 ? 0 : 0x82f63b78);
        }
        return ~value;
    }

    private void run() throws Exception {
        try (Socket game=new Socket("127.0.0.1",42821); Socket film=new Socket("127.0.0.1",42822)) {
            game.setTcpNoDelay(true);
            game.setSoTimeout(20000);
            BufferedReader stream=new BufferedReader(new InputStreamReader(game.getInputStream(),"UTF-8"));
            PrintWriter send=new PrintWriter(game.getOutputStream(),true);
            OutputStream frames=new BufferedOutputStream(film.getOutputStream());
            send.println("{\"type\":\"join\",\"name\":\"A16\"}");
            int last=-1;
            long ready=0;
            boolean requested=false;
            for(String line;(line=stream.readLine())!=null;) {
                JSONObject msg=new JSONObject(line);
                String type=msg.getString("type");
                if(type.equals("welcome")) welcome(msg);
                if(type.equals("lobby") && msg.getInt("peers")>=2 && !requested) {
                    if(ready==0) ready=System.nanoTime();
                    if(System.nanoTime()-ready>2000000000L) {
                        send.println("{\"type\":\"collapse\",\"seq\":1}");
                        requested=true;
                    }
                }
                if(!type.equals("frame")) continue;
                int tick=msg.getInt("tick");
                require(msg.getLong("epoch")==epoch && tick>last,"stale snapshot");
                String hash=msg.getString("hash");
                require(crc(line)==(int)Long.parseLong(hash,16),"state checksum");
                JSONArray bodies=msg.getJSONArray("states");
                Map<Integer,float[]> poses=new HashMap<>();
                for(int i=0;i<bodies.length();i++) {
                    JSONObject state=bodies.getJSONObject(i), key=state.getJSONObject("key");
                    int id=key.getInt("id");
                    require(owners.get(id)==key.getInt("generation") && state.getInt("tick")==tick,"stale owner");
                    require(poses.put(id,pose(state,"position"))==null,"duplicate pose");
                }
                require(poses.size()==owners.size(),"missing pose");
                draw(poses,tick,frames);
                accepted++;
                last=tick;
                send.println("{\"type\":\"ack\",\"tick\":"+tick+",\"hash\":\""+hash+"\"}");
                if(tick%60==0) System.out.println("A16 tick="+tick+" hash="+hash);
                if(tick==780) break;
            }
            require(last==780,"truncated session");
            System.out.println("A16 complete frames="+accepted);
        }
    }

    public static void main(String[] args) throws Exception {
        init();
        try(FileInputStream file=new FileInputStream(args[0])) {
            FileChannel data=file.getChannel();
            new Castle(data.map(FileChannel.MapMode.READ_ONLY,0,data.size()).order(LE)).run();
        }
    }
}
