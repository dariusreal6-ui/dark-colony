Shader "DarkColony/AdditiveLine"
{
    Properties
    {
        _Color ("Color", Color) = (1, 0.72, 0.2, 1)
        _EmissionStrength ("Emission Strength", Float) = 1.7
    }
    SubShader
    {
        Tags { "RenderType"="Transparent" "Queue"="Transparent+40" "RenderPipeline"="UniversalPipeline" "IgnoreProjector"="True" }
        Pass
        {
            Name "AdditiveForward"
            Tags { "LightMode"="UniversalForward" }
            Blend One One
            ZWrite Off
            Cull Off
            HLSLPROGRAM
            #pragma target 3.5
            #pragma vertex vert
            #pragma fragment frag
            #pragma multi_compile_instancing
            #include "Packages/com.unity.render-pipelines.universal/ShaderLibrary/Core.hlsl"
            CBUFFER_START(UnityPerMaterial)
                half4 _Color;
                half _EmissionStrength;
            CBUFFER_END
            struct Attributes { float4 positionOS : POSITION; half4 color : COLOR; UNITY_VERTEX_INPUT_INSTANCE_ID };
            struct Varyings { float4 positionCS : SV_POSITION; half4 color : COLOR; };
            Varyings vert(Attributes v) { Varyings o; UNITY_SETUP_INSTANCE_ID(v); o.positionCS = TransformObjectToHClip(v.positionOS.xyz); o.color = v.color * _Color; return o; }
            half4 frag(Varyings i) : SV_Target { return half4(i.color.rgb * _Color.rgb * _EmissionStrength, 1.0); }
            ENDHLSL
        }
    }
    Fallback Off
}
