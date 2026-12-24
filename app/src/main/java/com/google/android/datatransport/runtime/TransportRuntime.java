// بديل فاضي: قارئ الوجه يريد هالأصناف حتى يرسل إحصائيات لگوگل. ريشة ما ترسل شي، فكلها ما تسوي ولا شي.
package com.google.android.datatransport.runtime;

import com.google.android.datatransport.*;

public class TransportRuntime {
    private static final TransportRuntime ONE = new TransportRuntime();
    public static void initialize(android.content.Context context) {}
    public static TransportRuntime getInstance() { return ONE; }
    public TransportFactory newFactory(Destination destination) {
        return new TransportFactory() {
            @Override public <T> Transport<T> getTransport(String name, Class<T> type, Encoding encoding, Transformer<T, byte[]> transformer) {
                return event -> {};
            }
        };
    }
}
