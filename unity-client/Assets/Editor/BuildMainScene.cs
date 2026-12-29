using System.IO;
using DarkColony.Bridge;
using DarkColony.GlobalMap;
using DarkColony.UI;
using DarkColony.World;
using UnityEditor;
using UnityEditor.SceneManagement;
using UnityEngine;
using UnityEngine.EventSystems;
using UnityEngine.Rendering;
using UnityEngine.Rendering.Universal;
using UnityEngine.SceneManagement;
using UnityEngine.UI;

namespace DarkColony.EditorTools
{
    /// <summary>Batch entry: Unity.exe -batchmode -quit -projectPath ... -executeMethod DarkColony.EditorTools.BuildMainScene.CreateScene.</summary>
    public static class BuildMainScene
    {
        private const string SettingsDir = "Assets/Settings";
        private const string ScenePath = "Assets/Scenes/MainScene.unity";

        [MenuItem("DarkColony/Build Main Scene")]
        public static void CreateScene()
        {
            if (!Directory.Exists("Assets/Scenes")) { Directory.CreateDirectory("Assets/Scenes"); AssetDatabase.Refresh(); }
            ConfigureRenderPipeline();
            ConfigurePostProcessing();

            Scene scene = EditorSceneManager.NewScene(NewSceneSetup.EmptyScene, NewSceneMode.Single);
            ConfigureEnvironment();
            Camera camera = CreateCamera();
            CreateLight();
            CreateVolume();
            CreateGameRoot(camera);
            CreateCanvasAndEventSystem();
            EditorBuildSettings.scenes = new[] { new EditorBuildSettingsScene(ScenePath, true) };
            EditorSceneManager.MarkSceneDirty(scene);
            if (!EditorSceneManager.SaveScene(scene, ScenePath)) throw new System.InvalidOperationException("Could not save " + ScenePath);
            AssetDatabase.SaveAssets(); AssetDatabase.Refresh();
            Debug.Log("DARKCOLONY_BUILD_MAIN_SCENE_OK " + ScenePath);
        }

        public static void ValidateScene()
        {
            Scene scene = EditorSceneManager.OpenScene(ScenePath, OpenSceneMode.Single);
            if (!scene.IsValid()) throw new System.InvalidOperationException("MainScene is invalid");
            GameBootstrap boot = Object.FindAnyObjectByType<GameBootstrap>(); Camera cam = Object.FindAnyObjectByType<Camera>(); Canvas canvas = Object.FindAnyObjectByType<Canvas>();
            if (boot == null || cam == null || canvas == null || boot.worldRenderer == null || boot.globalMap == null || boot.hud == null || boot.audioManager == null || boot.cameraController == null) throw new System.InvalidOperationException("MainScene references are incomplete");
            if (GraphicsSettings.defaultRenderPipeline == null) throw new System.InvalidOperationException("URP pipeline asset is not assigned");
            Debug.Log("DARKCOLONY_VALIDATE_SCENE_OK");
        }

        private static void ConfigureRenderPipeline()
        {
            AssetDatabase.Refresh();
            UniversalRenderPipelineAsset pipeline = AssetDatabase.LoadAssetAtPath<UniversalRenderPipelineAsset>(SettingsDir + "/PC_RPAsset.asset");
            if (pipeline == null) throw new System.InvalidOperationException("URP asset Assets/Settings/PC_RPAsset.asset was not found. Restore it from the URP template before building the scene.");
            pipeline.supportsCameraDepthTexture = true; pipeline.supportsCameraOpaqueTexture = true; pipeline.shadowDistance = 95f; pipeline.msaaSampleCount = 2; pipeline.renderScale = 1f;
            EditorUtility.SetDirty(pipeline);
            GraphicsSettings.defaultRenderPipeline = pipeline;
            int oldQuality = QualitySettings.GetQualityLevel(); string[] names = QualitySettings.names;
            for (int i = 0; i < names.Length; i++) { QualitySettings.SetQualityLevel(i, false); QualitySettings.renderPipeline = pipeline; }
            QualitySettings.SetQualityLevel(Mathf.Clamp(oldQuality, 0, names.Length - 1), false);
            PlayerSettings.colorSpace = ColorSpace.Linear;
            AssetDatabase.SaveAssets();
        }

        private static void ConfigureEnvironment()
        {
            RenderSettings.skybox = null; RenderSettings.ambientMode = AmbientMode.Trilight;
            RenderSettings.ambientSkyColor = new Color(0.65f, 0.80f, 0.96f); RenderSettings.ambientEquatorColor = new Color(0.50f, 0.63f, 0.74f); RenderSettings.ambientGroundColor = new Color(0.25f, 0.28f, 0.24f);
            RenderSettings.fog = false; RenderSettings.reflectionIntensity = 0.55f; RenderSettings.defaultReflectionMode = DefaultReflectionMode.Custom;
        }

        private static Camera CreateCamera()
        {
            var go = new GameObject("Main Camera"); go.tag = "MainCamera"; Camera cam = go.AddComponent<Camera>(); go.AddComponent<AudioListener>(); go.AddComponent<CameraController>();
            cam.clearFlags = CameraClearFlags.SolidColor; cam.backgroundColor = new Color(0.56f, 0.77f, 0.94f); cam.fieldOfView = 42f; cam.nearClipPlane = 0.25f; cam.farClipPlane = 2600f; cam.allowHDR = true; cam.allowMSAA = true;
            UniversalAdditionalCameraData data = go.AddComponent<UniversalAdditionalCameraData>(); data.renderPostProcessing = true; data.renderShadows = true; data.antialiasing = AntialiasingMode.SubpixelMorphologicalAntiAliasing; data.antialiasingQuality = AntialiasingQuality.High; data.requiresColorOption = CameraOverrideOption.On; data.requiresDepthOption = CameraOverrideOption.On;
            go.transform.position = new Vector3(-16f, 20f, -15f); go.transform.LookAt(new Vector3(8f, 0.5f, 9f));
            return cam;
        }

        private static void CreateLight()
        {
            var go = new GameObject("Sun — bright morning"); Light light = go.AddComponent<Light>(); light.type = LightType.Directional; light.color = new Color(1f, 0.91f, 0.77f); light.intensity = 1.8f; light.shadows = LightShadows.Soft; light.shadowStrength = 0.68f; light.shadowBias = 0.04f; light.shadowNormalBias = 0.35f;
            go.transform.rotation = Quaternion.Euler(47f, -32f, 0f); RenderSettings.sun = light;
            var fillGo = new GameObject("Cool rim fill"); Light fill = fillGo.AddComponent<Light>(); fill.type = LightType.Directional; fill.color = new Color(0.52f, 0.69f, 0.96f); fill.intensity = 0.34f; fill.shadows = LightShadows.None; fillGo.transform.rotation = Quaternion.Euler(30f, 150f, 0f);
        }

        private static void ConfigurePostProcessing()
        {
            VolumeProfile profile = AssetDatabase.LoadAssetAtPath<VolumeProfile>(SettingsDir + "/SampleSceneProfile.asset");
            if (profile == null) return;
            if (profile.TryGet(out Tonemapping tonemapping)) { tonemapping.mode.Override(TonemappingMode.ACES); tonemapping.mode.overrideState = true; }
            if (profile.TryGet(out Bloom bloom)) { bloom.intensity.Override(0.48f); bloom.threshold.Override(1.05f); bloom.scatter.Override(0.65f); bloom.tint.Override(new Color(1f, 0.93f, 0.82f)); bloom.highQualityFiltering.Override(true); }
            if (profile.TryGet(out Vignette vignette)) { vignette.intensity.Override(0.17f); vignette.smoothness.Override(0.46f); }
            if (!profile.TryGet(out ColorAdjustments grade)) grade = profile.Add<ColorAdjustments>(true);
            grade.postExposure.Override(0.40f); grade.contrast.Override(8f); grade.saturation.Override(10f);
            if (profile.TryGet(out MotionBlur motionBlur)) motionBlur.active = false;
            EditorUtility.SetDirty(profile); AssetDatabase.SaveAssets();
        }

        private static void CreateVolume()
        {
            var go = new GameObject("Global Volume — ACES + Bloom"); Volume volume = go.AddComponent<Volume>(); volume.isGlobal = true; volume.priority = 10f;
            volume.sharedProfile = AssetDatabase.LoadAssetAtPath<VolumeProfile>(SettingsDir + "/SampleSceneProfile.asset");
        }

        private static void CreateGameRoot(Camera camera)
        {
            var root = new GameObject("GameRoot"); var boot = root.AddComponent<GameBootstrap>();
            var local = new GameObject("LocalWorld"); local.transform.SetParent(root.transform, false); var world = local.AddComponent<HexWorldRenderer>();
            var global = new GameObject("GlobalMap"); global.transform.SetParent(root.transform, false); var map = global.AddComponent<GlobalMap3DRenderer>();
            var audio = new GameObject("AudioManager"); audio.transform.SetParent(root.transform, false); var audioManager = audio.AddComponent<AudioManager>();
            boot.worldRenderer = world; boot.globalMap = map; boot.audioManager = audioManager; boot.cameraController = camera.GetComponent<CameraController>();
            boot.seed = 20261225; boot.dataDirectory = @"D:\DarkColony\data"; boot.playerId = 1; boot.fixedTickRate = 10f; boot.maxTicksPerFrame = 5;
            root.AddComponent<DarkColony.Debugging.DevDebugPanel>();
        }

        private static void CreateCanvasAndEventSystem()
        {
            var canvasGo = new GameObject("Canvas", typeof(RectTransform), typeof(Canvas), typeof(CanvasScaler), typeof(GraphicRaycaster)); Canvas canvas = canvasGo.GetComponent<Canvas>(); canvas.renderMode = RenderMode.ScreenSpaceOverlay; canvas.sortingOrder = 50;
            CanvasScaler scaler = canvasGo.GetComponent<CanvasScaler>(); scaler.uiScaleMode = CanvasScaler.ScaleMode.ScaleWithScreenSize; scaler.referenceResolution = new Vector2(1920f, 1080f); scaler.matchWidthOrHeight = 0.5f;
            canvasGo.AddComponent<GameHudController>();
            if (Object.FindAnyObjectByType<EventSystem>() == null) { var es = new GameObject("EventSystem", typeof(EventSystem), typeof(StandaloneInputModule)); es.transform.SetAsFirstSibling(); }
        }
    }
}
