using System.Buffers.Binary;
using System.IO;
using System.Text;
using System.Text.Json;

namespace SelfRemote.Hilfe.Rights;

internal enum PictureCall { Section = 1, Open, Take, HasNext, Close }

internal enum InputKind : byte { Event = 1, Screen, Cursor }

/// What the help program and the agent say to each other. Two pipes: one asks for pictures and waits
/// for the answer, the other carries mouse and keyboard there and the shape of the pointer back.
internal static class RightsWire
{
    internal const int CallNumbers = 8;
    internal const int CallBytes = CallNumbers * sizeof(long);
    internal const int AnswerBytes = 3 * sizeof(int);
    internal const int MaxSide = 16384;
    private const int MaxMessage = 64 * 1024;

    internal static string Pictures(string name) => $"SelfRemote-{name}-bild";
    internal static string Input(string name) => $"SelfRemote-{name}-eingabe";

    internal static void WriteCall(Stream pipe, PictureCall call, params ReadOnlySpan<long> numbers)
    {
        Span<byte> bytes = stackalloc byte[CallBytes];
        bytes.Clear();
        BinaryPrimitives.WriteInt64LittleEndian(bytes, (long)call);
        for (int i = 0; i < numbers.Length; i++)
            BinaryPrimitives.WriteInt64LittleEndian(bytes[((i + 1) * sizeof(long))..], numbers[i]);
        pipe.Write(bytes);
    }

    internal static long[] ReadCall(Stream pipe)
    {
        Span<byte> bytes = stackalloc byte[CallBytes];
        pipe.ReadExactly(bytes);
        var numbers = new long[CallNumbers];
        for (int i = 0; i < CallNumbers; i++) numbers[i] = BinaryPrimitives.ReadInt64LittleEndian(bytes[(i * sizeof(long))..]);
        return numbers;
    }

    internal static void WriteAnswer(Stream pipe, int result, int width = 0, int height = 0)
    {
        Span<byte> bytes = stackalloc byte[AnswerBytes];
        BinaryPrimitives.WriteInt32LittleEndian(bytes, result);
        BinaryPrimitives.WriteInt32LittleEndian(bytes[4..], width);
        BinaryPrimitives.WriteInt32LittleEndian(bytes[8..], height);
        pipe.Write(bytes);
    }

    internal static (int Result, int Width, int Height) ReadAnswer(Stream pipe)
    {
        Span<byte> bytes = stackalloc byte[AnswerBytes];
        pipe.ReadExactly(bytes);
        return (BinaryPrimitives.ReadInt32LittleEndian(bytes), BinaryPrimitives.ReadInt32LittleEndian(bytes[4..]),
            BinaryPrimitives.ReadInt32LittleEndian(bytes[8..]));
    }

    internal static void WriteMessage<T>(Stream pipe, InputKind kind, T message)
    {
        byte[] json = Encoding.UTF8.GetBytes(JsonSerializer.Serialize(message));
        if (json.Length > MaxMessage) return;
        var bytes = new byte[json.Length + 5];
        bytes[0] = (byte)kind;
        BinaryPrimitives.WriteInt32LittleEndian(bytes.AsSpan(1), json.Length);
        json.CopyTo(bytes, 5);
        pipe.Write(bytes);
    }

    /// Ends with an EndOfStreamException when the other side is gone.
    internal static (InputKind Kind, byte[] Json) ReadMessage(Stream pipe)
    {
        Span<byte> head = stackalloc byte[5];
        pipe.ReadExactly(head);
        int length = BinaryPrimitives.ReadInt32LittleEndian(head[1..]);
        if (length is < 0 or > MaxMessage) throw new InvalidDataException("Message too long.");
        var json = new byte[length];
        pipe.ReadExactly(json);
        return ((InputKind)head[0], json);
    }
}
