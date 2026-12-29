Shader "DarkColony/CloudFog"
{
    Properties
    {
        _Color ("Fog Deep Color", Color) = (0.07, 0.10, 0.17, 1)
        _ScatterColor ("Fog Light Color", Color) = (0.29, 0.37, 0.53, 1)
        _Opacity ("Opacity", Range(0,1)) = 0.75
        _NoiseScale ("Noise Scale", Float) = 0.26
        _NoiseSpeed ("Noise Speed", Float) = 0.06
        _LayerOffset ("Layer Offset", Float) = 0
        _UseMask ("Use Visibility Mask", Float) = 1
        _FogMaskTex ("Visibility Mask (R explored, G visible)", 2D) = "black" {}
        _WorldMin ("World Min (XZ)", Vector) = (0,0,0,0)
        _WorldSize ("World Size (W,D,1/W,1/D)", Vector) = (1,1,1,1)
    }
    SubShader
    {
        Tags { "RenderType"="Transparent" "Queue"="Transparent+20" "RenderPipeline"="UniversalPipeline" "IgnoreProjector"="True" }
        Pass
        {
            Name "FogForward"
            Tags { "LightMode"="UniversalForward" }
            Blend SrcAlpha OneMinusSrcAlpha
            ZWrite Off
            Cull Off
            HLSLPROGRAM
            #pragma target 3.5
            #pragma vertex vert
            #pragma fragment frag
            #include "Packages/com.unity.render-pipelines.universal/ShaderLibrary/Core.hlsl"
            TEXTURE2D(_FogMaskTex);
            SAMPLER(sampler_FogMaskTex);
            CBUFFER_START(UnityPerMaterial)
                half4 _Color;
                half4 _ScatterColor;
                half _Opacity;
                half _NoiseScale;
                half _NoiseSpeed;
                half _LayerOffset;
                half _UseMask;
                float4 _WorldMin;
                float4 _WorldSize;
            CBUFFER_END
            struct Attributes { float4 positionOS : POSITION; };
            struct Varyings { float4 positionCS : SV_POSITION; float3 positionWS : TEXCOORD0; };
            Varyings vert(Attributes v)
            {
                Varyings o; o.positionWS = TransformObjectToWorld(v.positionOS.xyz); o.positionCS = TransformWorldToHClip(o.positionWS); return o;
            }
            float Hash21(float2 p) { p = frac(p * float2(123.34, 345.45)); p += dot(p, p + 34.345); return frac(p.x * p.y); }
            float Noise(float2 p)
            {
                float2 i = floor(p); float2 f = frac(p); f = f * f * (3.0 - 2.0 * f);
                return lerp(lerp(Hash21(i), Hash21(i + float2(1, 0)), f.x), lerp(Hash21(i + float2(0, 1)), Hash21(i + float2(1, 1)), f.x), f.y);
            }
            float Fbm(float2 p) { return Noise(p) * 0.58 + Noise(p * 2.07 + 17.0) * 0.28 + Noise(p * 4.13 - 31.0) * 0.14; }
            half4 frag(Varyings i) : SV_Target
            {
                float2 maskUV = (i.positionWS.xz - _WorldMin.xy) * _WorldSize.zw;
                float2 visibility = _UseMask > 0.5 ? SAMPLE_TEXTURE2D(_FogMaskTex, sampler_FogMaskTex, maskUV).rg : float2(0, 0);
                float explored = visibility.r; float visible = visibility.g;
                float2 p = i.positionWS.xz * _NoiseScale + float2(_LayerOffset * 19.0, _Time.y * _NoiseSpeed + _LayerOffset * 11.0);
                float n = Fbm(p + float2(0.0, _Time.y * _NoiseSpeed * 0.45));
                float wisps = Fbm(p * 1.9 - float2(_Time.y * _NoiseSpeed * 0.7, _LayerOffset * 5.0));
                float density = saturate(1.0 - explored) * 0.93 + (1.0 - visible) * explored * 0.24;
                float shape = smoothstep(0.22, 0.78, n * 0.72 + wisps * 0.38 + _LayerOffset * 0.10);
                float alpha = saturate(density * (0.56 + 0.52 * shape) * _Opacity);
                float edgeFade = saturate(maskUV.x * 18.0) * saturate((1.0 - maskUV.x) * 18.0) * saturate(maskUV.y * 18.0) * saturate((1.0 - maskUV.y) * 18.0);
                // Keep fog solid for unexplored sectors, fade only the outermost border to avoid a hard quad silhouette.
                alpha *= lerp(1.0, edgeFade, 0.20 * (1.0 - explored));
                half3 color = lerp(_Color.rgb, _ScatterColor.rgb, saturate(wisps * 0.72 + _LayerOffset * 0.54));
                return half4(color, alpha);
            }
            ENDHLSL
        }
    }
    Fallback Off
}
