// SPDX-License-Identifier: GPL-3.0-or-later
// Local build adapter for the flattened Waydroid Android 13 image. The SDK
// supplies dexlib2. Keep all platform code and build artifacts on this machine.
import com.android.tools.smali.dexlib2.DexFileFactory;
import com.android.tools.smali.dexlib2.Opcode;
import com.android.tools.smali.dexlib2.Opcodes;
import com.android.tools.smali.dexlib2.builder.MutableMethodImplementation;
import com.android.tools.smali.dexlib2.builder.instruction.BuilderInstruction21t;
import com.android.tools.smali.dexlib2.iface.Method;
import com.android.tools.smali.dexlib2.iface.instruction.formats.Instruction22c;
import com.android.tools.smali.dexlib2.iface.reference.FieldReference;
import com.android.tools.smali.dexlib2.immutable.ImmutableMethod;
import com.android.tools.smali.dexlib2.rewriter.DexRewriter;
import com.android.tools.smali.dexlib2.rewriter.Rewriter;
import com.android.tools.smali.dexlib2.rewriter.RewriterModule;
import com.android.tools.smali.dexlib2.rewriter.Rewriters;
import java.util.ArrayList;
import java.util.List;

public final class NetworkStatsMaps extends RewriterModule {
    private static final String SERVICE = "Lcom/android/server/net/NetworkStatsService;";
    private static final String MAP = "Landroid/net/connectivity/com/android/net/module/util/IBpfMap;";
    private static final List<String> MAPS = List.of("mCookieTagMap", "mStatsMapA", "mStatsMapB",
            "mUidCounterSetMap", "mAppUidStatsMap");
    private boolean found;

    @Override public Rewriter<Method> getMethodRewriter(Rewriters rewriters) {
        return method -> {
            if (!method.getDefiningClass().equals(SERVICE)
                    || !method.getName().equals("deleteKernelTagData")) return method;
            if (!method.getParameterTypes().equals(List.of("I")) || !method.getReturnType().equals("V"))
                throw new IllegalArgumentException("Unexpected UID cleanup signature");

            // Each provider may independently return null on a failed map open.
            // Guard its operation only, jumping to the next field read (or the
            // existing return). Preserve per-map errno handling and recorder cleanup.
            var body = new MutableMethodImplementation(method.getImplementation());
            var code = body.getInstructions();
            var fields = new ArrayList<String>();
            var reads = new ArrayList<Integer>();
            for (int i = 0; i < code.size(); i++) {
                if (code.get(i).getOpcode() != Opcode.IGET_OBJECT) continue;
                var read = (Instruction22c) code.get(i);
                var field = (FieldReference) read.getReference();
                if (!field.getDefiningClass().equals(SERVICE) || !field.getType().equals(MAP))
                    throw new IllegalArgumentException("Unexpected cleanup field");
                fields.add(field.getName());
                reads.add(i);
            }
            int end = code.size() - 1;
            if (!fields.equals(MAPS) || reads.get(0) != 0 || code.get(end).getOpcode() != Opcode.RETURN_VOID)
                throw new IllegalArgumentException("Unexpected UID cleanup body");
            for (int i = reads.size() - 1; i >= 0; --i) {
                int at = reads.get(i);
                int reg = ((Instruction22c) code.get(at)).getRegisterA();
                var next = body.newLabelForIndex(end);
                body.addInstruction(at + 1, new BuilderInstruction21t(Opcode.IF_EQZ, reg, next));
                end = at;
            }
            found = true;
            return new ImmutableMethod(SERVICE, method.getName(), method.getParameters(), "V",
                    method.getAccessFlags(), method.getAnnotations(), method.getHiddenApiRestrictions(), body);
        };
    }

    public static void main(String[] args) throws Exception {
        var dex = DexFileFactory.loadDexFile(args[0], Opcodes.forDexVersion(39));
        var adapter = new NetworkStatsMaps();
        var output = new DexRewriter(adapter).getDexFileRewriter().rewrite(dex);
        DexFileFactory.writeDexFile(args[1], output);
        if (!adapter.found) throw new IllegalArgumentException("Missing NetworkStatsService cleanup");
    }
}
