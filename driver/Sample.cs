static class Sample
{
    // Datos ficticios confinados a la conexión SQLite en memoria.
    public const string Data = """
        CREATE TABLE Clientes (Id INTEGER PRIMARY KEY, Nombre TEXT, Ciudad TEXT);
        INSERT INTO Clientes VALUES
          (1,'Ana Torres','Monterrey'), (2,'Luis Herrera','Guadalajara'),
          (3,'Sofía Vargas','Puebla'), (4,'Diego Castro','Querétaro'),
          (5,'Valeria Mendoza','Ciudad de México'), (6,'Emilio Ramos','Mérida'),
          (7,'Mariana Silva','Toluca'), (8,'Daniel Cruz','León'),
          (9,'Andrea Luna','Chihuahua'), (10,'Raúl Flores','Tijuana');
        CREATE TABLE Productos (Id INTEGER PRIMARY KEY, Producto TEXT, Precio REAL);
        INSERT INTO Productos VALUES (1,'Teclado',1350.00),(2,'Monitor',6899.00),
          (3,'Audífonos',1299.50),(4,'Cámara',2799.00),(5,'Mouse',549.90);
        CREATE TABLE Pedidos (Id INTEGER PRIMARY KEY, ClienteId INTEGER, ProductoId INTEGER,
          Cantidad INTEGER, Fecha TEXT, Estado TEXT);
        WITH RECURSIVE serie(n) AS (SELECT 0 UNION ALL SELECT n+1 FROM serie WHERE n < 59)
        INSERT INTO Pedidos
          SELECT 1084-n, n%10+1, (n*7)%5+1, 1+n%3, date('2026-12-18','-'||n||' days'),
                 CASE n%4 WHEN 0 THEN 'Enviado' WHEN 2 THEN 'Pendiente' ELSE 'Entregado' END
          FROM serie;
        CREATE VIEW Ventas AS
          SELECT p.Id AS Pedido, c.Nombre AS Cliente, c.Ciudad, a.Producto,
                 p.Fecha, p.Estado, ROUND(p.Cantidad*a.Precio,2) AS Total
          FROM Pedidos AS p JOIN Clientes AS c ON p.ClienteId=c.Id
          JOIN Productos AS a ON p.ProductoId=a.Id;
        """;
}
