using System.IO;
using UnityEditor;
using UnityEditor.SceneManagement;
using UnityEngine;
using UnityEngine.Rendering;
using UnityEngine.SceneManagement;

namespace Asterelle
{
    [InitializeOnLoad]
    public static class AsterelleImport
    {
        private const string DataPath = "Assets/Asterelle/Projet.json";
        private const string GlbPath = "Assets/Asterelle/Decor.glb";
        private const string ScenePath = "Assets/Asterelle/Jeu.unity";
        static AsterelleImport() { EditorApplication.delayCall += OpenOnImport; }
        private static void OpenOnImport()
        {
            if (EditorApplication.isPlayingOrWillChangePlaymode || File.Exists(ScenePath) || !File.Exists(DataPath)) return;
            Import();
        }
        [MenuItem("Asterelle/Préparer la scène")]
        public static void Import()
        {
            if (File.Exists(ScenePath)) { EditorSceneManager.OpenScene(ScenePath); return; }
            var source = AssetDatabase.LoadAssetAtPath<TextAsset>(DataPath);
            if (!source) return;
            var data = JsonUtility.FromJson<AsterelleLevel.Project>(source.text);
            var decorated = File.Exists(GlbPath);
            var model = decorated ? AssetDatabase.LoadAssetAtPath<GameObject>(GlbPath) : null;
            if (decorated && !model)
            {
                Debug.LogWarning("Asterelle : attends l’installation de glTFast puis choisis Asterelle > Préparer la scène.");
                return;
            }
            Scene scene = EditorSceneManager.NewScene(NewSceneSetup.EmptyScene, NewSceneMode.Single);
            var cameraObject = new GameObject("Caméra", typeof(Camera), typeof(AudioListener));
            cameraObject.tag = "MainCamera";
            var camera = cameraObject.GetComponent<Camera>();
            camera.clearFlags = CameraClearFlags.SolidColor;
            camera.backgroundColor = ReadColor(data.scene?.sky, new Color(.15f,.17f,.25f));
            RenderSettings.ambientMode = AmbientMode.Flat;
            RenderSettings.ambientLight = new Color(.53f,.52f,.59f);
            var sun = new GameObject("Lumière", typeof(Light)).GetComponent<Light>();
            sun.type = LightType.Directional;
            sun.color = ReadColor(data.scene?.color, Color.white);
            sun.intensity = data.scene != null ? Mathf.Max(.4f, data.scene.power / 1.5f) : 1.1f;
            sun.transform.rotation = Quaternion.Euler(data.scene?.height ?? 50f, -(data.scene?.azimuth ?? 40f), 0);
            if (model)
            {
                var world = (GameObject)Object.Instantiate(model);
                world.name = "Décor Asterelle";
                foreach (var mesh in world.GetComponentsInChildren<MeshFilter>())
                {
                    if (!mesh.sharedMesh || mesh.GetComponent<Collider>()) continue;
                    var collider = mesh.gameObject.AddComponent<MeshCollider>();
                    collider.sharedMesh = mesh.sharedMesh;
                }
                var start = data.scene.point;
                var player = new GameObject("Joueur", typeof(CharacterController), typeof(AsterelleWalk));
                player.transform.position = new Vector3(start[0], start[1] - 1.65f, -start[2]);
                player.transform.rotation = Quaternion.Euler(0, -data.scene.angle, 0);
                var body = player.GetComponent<CharacterController>();
                body.height = 1.8f; body.radius = .32f; body.center = new Vector3(0, .9f, 0);
                camera.transform.SetParent(player.transform, false);
                camera.transform.localPosition = new Vector3(0, 1.65f, 0);
                player.GetComponent<AsterelleWalk>().eyes = camera;
            }
            else
            {
                var game = new GameObject("Niveaux Asterelle", typeof(AsterelleLevel)).GetComponent<AsterelleLevel>();
                game.source = source; game.cameraView = camera;
            }
            EditorSceneManager.SaveScene(scene, ScenePath);
            EditorBuildSettings.scenes = new[] { new EditorBuildSettingsScene(ScenePath, true) };
        }
        private static Color ReadColor(string text, Color fallback) => ColorUtility.TryParseHtmlString(text, out var value) ? value : fallback;
    }
}
