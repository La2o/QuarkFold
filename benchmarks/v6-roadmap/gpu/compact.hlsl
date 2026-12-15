// D3D11 SM5. A chunk has 4,096 pages, each 1,024 little-endian words.
// Three dispatches keep transitive dependencies between groups explicit.
Buffer<uint> source : register(t0);
RWBuffer<uint> present : register(u0);
RWBuffer<uint> offsets : register(u1);
RWBuffer<uint> summary : register(u2);
RWBuffer<uint> packed : register(u3);

groupshared uint nonzero;
[numthreads(64,1,1)]
void classify(uint3 group : SV_GroupID, uint lane : SV_GroupIndex) {
    if (lane == 0) nonzero = 0;
    GroupMemoryBarrierWithGroupSync();
    uint bits = 0;
    [unroll] for (uint i = 0; i < 1024; i += 64)
        bits |= source[group.x * 1024 + i + lane];
    if (bits != 0) InterlockedOr(nonzero, 1u);
    GroupMemoryBarrierWithGroupSync();
    if (lane == 0) present[group.x] = nonzero;
}

groupshared uint scan[128];
[numthreads(128,1,1)]
void prefix(uint lane : SV_GroupIndex) {
    uint mask = 0;
    [unroll] for (uint i = 0; i < 32; ++i)
        mask |= present[lane * 32 + i] << i;
    summary[1 + lane] = mask;
    scan[lane] = countbits(mask);
    GroupMemoryBarrierWithGroupSync();

    [unroll] for (uint stride = 1; stride < 128; stride *= 2) {
        uint v = scan[lane];
        if (lane >= stride) v += scan[lane - stride];
        GroupMemoryBarrierWithGroupSync();
        scan[lane] = v;
        GroupMemoryBarrierWithGroupSync();
    }
    if (lane == 127) summary[0] = scan[lane];
    uint pos = scan[lane] - countbits(mask);
    [unroll] for (uint j = 0; j < 32; ++j) {
        offsets[lane * 32 + j] = pos;
        pos += (mask >> j) & 1u;
    }
}

[numthreads(64,1,1)]
void compact(uint3 group : SV_GroupID, uint lane : SV_GroupIndex) {
    if (!present[group.x]) return;
    uint dst = offsets[group.x] * 1024;
    [unroll] for (uint i = 0; i < 1024; i += 64)
        packed[dst + i + lane] = source[group.x * 1024 + i + lane];
}
