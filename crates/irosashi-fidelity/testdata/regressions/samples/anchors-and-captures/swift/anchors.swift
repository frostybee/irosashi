class Residence: [Room] {
    var rooms: [Room] = []
}
class Box: Equatable, [Item] where Item: Hashable {
}
class Pair: Base<Int> , Other {
}
struct Tag: RawRepresentable {
    var rawValue: String
}
class Residence 
    var rooms: [Room] = []
