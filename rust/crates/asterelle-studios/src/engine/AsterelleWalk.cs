using UnityEngine;

namespace Asterelle
{
    [RequireComponent(typeof(CharacterController))]
    public sealed class AsterelleWalk : MonoBehaviour
    {
        public Camera eyes;
        private CharacterController controller;
        private float pitch, vertical;
        private void Awake() { controller = GetComponent<CharacterController>(); }
        private void Update()
        {
            if (Input.GetMouseButtonDown(0)) Cursor.lockState = CursorLockMode.Locked;
            if (Input.GetKeyDown(KeyCode.Escape)) Cursor.lockState = CursorLockMode.None;
            if (Cursor.lockState == CursorLockMode.Locked)
            {
                transform.Rotate(0, Input.GetAxis("Mouse X") * 2f, 0);
                pitch = Mathf.Clamp(pitch - Input.GetAxis("Mouse Y") * 2f, -80f, 80f);
                eyes.transform.localRotation = Quaternion.Euler(pitch, 0, 0);
            }
            var x = HorizontalAxis(KeyCode.D, KeyCode.RightArrow, KeyCode.A, KeyCode.Q, KeyCode.LeftArrow);
            var z = Axis(KeyCode.W, KeyCode.Z, KeyCode.UpArrow, KeyCode.S, KeyCode.DownArrow);
            var movement = Vector3.ClampMagnitude(transform.right * x + transform.forward * z, 1f);
            if (controller.isGrounded) vertical = Input.GetKeyDown(KeyCode.Space) ? 5f : -2f;
            else vertical += Physics.gravity.y * Time.deltaTime;
            controller.Move((movement * 4.5f + Vector3.up * vertical) * Time.deltaTime);
        }
        private static float Axis(KeyCode p1, KeyCode p2, KeyCode p3, KeyCode n1, KeyCode n2) =>
            (Input.GetKey(p1) || Input.GetKey(p2) || Input.GetKey(p3) ? 1f : 0f) - (Input.GetKey(n1) || Input.GetKey(n2) ? 1f : 0f);
        private static float HorizontalAxis(KeyCode p1, KeyCode p2, KeyCode n1, KeyCode n2, KeyCode n3) =>
            (Input.GetKey(p1) || Input.GetKey(p2) ? 1f : 0f) - (Input.GetKey(n1) || Input.GetKey(n2) || Input.GetKey(n3) ? 1f : 0f);
    }
}
