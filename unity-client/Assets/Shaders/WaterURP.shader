Shader "DarkColony/WaterURP"
{
    Properties
    {
        _ShallowColor ("Shallow Turquoise", Color) = (0.16, 0.78, 0.74, 1)
        _DeepColor ("Deep Ocean", Color) = (0.025, 0.20, 0.38, 1)
        _FoamColor ("Foam", Color) = (0.91, 0.98, 1.0, 1)
        _SunColor ("Sun Glint", Color) = (1.0, 0.94, 0.78, 1)
        _WaveScale ("Wave Scale", Float) = 0.42
        _WaveSpeed ("Wave Speed", Float) = 1.15
        _WaveHeight ("Wave Normal Strength", Float) = 0.34
        _DepthRange ("Shallow Depth Range", Float) = 5.5
        _FoamWidth ("Shore Foam Width", Float) = 0.26
        _EdgeFade ("Ocean Edge Alpha Fade (UV)", Range(0.001, 0.4)) = 0.09
    }
    SubShader
    {
        Tags { "RenderType"="Transparent" "Queue"="Transparent" "RenderPipeline"="UniversalPipeline" "IgnoreProjector"="True" }
        Pass
        {
            Name "WaterForward"
            Tags { "LightMode"="UniversalForward" }
            Blend SrcAlpha OneMinusSrcAlpha
            ZWrite Off
            ZTest LEqual
            Cull Off
            HLSLPROGRAM
            #pragma target 3.5
            #pragma vertex vert
            #pragma fragment frag
            #pragma multi_compile _ _MAIN_LIGHT_SHADOWS _MAIN_LIGHT_SHADOWS_CASCADE _MAIN_LIGHT_SHADOWS_SCREEN
            #pragma multi_compile_fragment _ _SHADOWS_SOFT
            #include "Packages/com.unity.render-pipelines.universal/ShaderLibrary/Core.hlsl"
            #include "Packages/com.unity.render-pipelines.universal/ShaderLibrary/Lighting.hlsl"
            #include "Packages/com.unity.render-pipelines.universal/ShaderLibrary/DeclareDepthTexture.hlsl"
            CBUFFER_START(UnityPerMaterial)
                half4 _ShallowColor;
                half4 _DeepColor;
                half4 _FoamColor;
                half4 _SunColor;
                half _WaveScale;
                half _WaveSpeed;
                half _WaveHeight;
                half _DepthRange;
                half _FoamWidth;
                half _EdgeFade;
            CBUFFER_END
            struct Attributes { float4 positionOS : POSITION; float2 uv : TEXCOORD0; };
            struct Varyings
            {
                float4 positionCS : SV_POSITION;
                float3 positionWS : TEXCOORD0;
                float4 screenPos : TEXCOORD1;
                float2 uv : TEXCOORD2;
            };
            Varyings vert(Attributes v)
            {
                Varyings o;
                o.positionWS = TransformObjectToWorld(v.positionOS.xyz);
                o.positionCS = TransformWorldToHClip(o.positionWS);
                o.screenPos = ComputeScreenPos(o.positionCS);
                o.uv = v.uv;
                return o;
            }
            half4 frag(Varyings i) : SV_Target
            {
                float2 screenUV = i.screenPos.xy / max(i.screenPos.w, 0.0001);
                float rawDepth = SampleSceneDepth(screenUV);
                float sceneEye = LinearEyeDepth(rawDepth, _ZBufferParams);
                float waterEye = LinearEyeDepth(i.positionCS.z, _ZBufferParams);
                float depthDiff = max(0.0, sceneEye - waterEye);
                float shallow = 1.0 - saturate(depthDiff / max(_DepthRange, 0.01));
                float2 p = i.positionWS.xz * _WaveScale;
                float time = _Time.y * _WaveSpeed;
                float2 slope = float2(0, 0);
                slope.x += 0.60 * cos(p.x * 0.92 + time * 1.20) + 0.32 * cos((p.x + p.y * 0.55) * 2.25 - time * 1.37);
                slope.y += 0.55 * cos(p.y * 1.08 - time * 1.05) + 0.28 * cos((p.y - p.x * 0.48) * 2.40 + time * 1.27);
                slope += float2(cos(p.x * 3.7 + p.y * 1.2 + time * 2.2), sin(p.y * 3.3 - p.x * 0.8 - time * 2.0)) * 0.10;
                float3 n = normalize(float3(-slope.x * _WaveHeight, 1.0, -slope.y * _WaveHeight));
                float3 viewDir = GetWorldSpaceNormalizeViewDir(i.positionWS);
                float fresnel = pow(1.0 - saturate(dot(n, viewDir)), 3.0);
                float4 shadowCoord = TransformWorldToShadowCoord(i.positionWS);
                Light sun = GetMainLight(shadowCoord);
                float3 halfDir = normalize(sun.direction + viewDir);
                float spec = pow(saturate(dot(n, halfDir)), 180.0) * 2.4;
                float sparkle = pow(saturate(dot(n, halfDir)), 520.0) * 5.0;
                float3 ripple = float3(sin(p.x * 7.0 + time * 2.7), sin(p.y * 6.1 - time * 2.1), sin((p.x + p.y) * 5.3 + time)) * 0.5 + 0.5;
                float foamNoise = saturate(ripple.x * 0.55 + ripple.y * 0.35 + ripple.z * 0.10);
                float foamBand = 1.0 - smoothstep(0.0, max(_FoamWidth, 0.001), depthDiff);
                float foam = saturate(foamBand * (1.05 - foamNoise * 0.42));
                float3 water = lerp(_DeepColor.rgb, _ShallowColor.rgb, pow(shallow, 1.35));
                water = lerp(water, half3(0.46, 0.68, 0.82), fresnel * 0.40);
                water += _SunColor.rgb * (spec + sparkle) * (0.55 + 0.45 * saturate(sun.shadowAttenuation));
                water = lerp(water, _FoamColor.rgb, foam * 0.88);
                half alpha = lerp(0.72, 0.95, shallow * 0.65 + foam * 0.25);
                float edge = min(min(i.uv.x, 1.0 - i.uv.x), min(i.uv.y, 1.0 - i.uv.y));
                alpha *= smoothstep(0.0, max(_EdgeFade, 0.0001), edge);
                return half4(water, alpha);
            }
            ENDHLSL
        }
    }
    Fallback Off
}
